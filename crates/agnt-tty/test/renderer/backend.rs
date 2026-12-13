//! TtyBackend tests: per-family decoration, the indicator clock, the color
//! gate, the measure/render contract, and wrap parity with the plain backend.

use agnt_render::transcript::entry::{
    BannerEntry, MessageEntry, NoticeEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use agnt_render::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, ToolName,
};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Color, Gallery, PlainBackend, RenderBackend, RowRect, Theme, ThemeName};
use agnt_runtime::protocol::events::ToolCall;

use crate::renderer::backend::TtyBackend;

// ---------------------------------------------------------------------------
// Family decoration
// ---------------------------------------------------------------------------

/// The user turn carries the `[user] ` prefix on its first row; the assistant
/// turn carries none.
#[test]
fn test_renderer_backend_message_role_decides_the_prefix() -> Result<()> {
    // -- Setup & Fixtures
    let user = message_entry(MessageRole::User, "hello");
    let assistant = message_entry(MessageRole::Assistant, "hi");

    // -- Exec
    let user_rows = render(&user, 40, false);
    let assistant_rows = render(&assistant, 40, false);

    // -- Check
    assert_eq!(user_rows, ["[user] hello"]);
    assert_eq!(assistant_rows, ["hi"]);
    Ok(())
}

/// A tool's first row is the `[tool] ` prefix, the status indicator, the name,
/// and the call line derived from its own arguments; the preview content
/// follows on its own rows.
#[test]
fn test_renderer_backend_tool_row_carries_prefix_indicator_and_call_line() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        "read",
        r#"{"path":"a.rs"}"#,
        Some(plain_display("fn a() {}")),
    );

    // -- Exec
    let rows = render(&entry, 40, false);

    // -- Check
    assert_eq!(rows, ["[tool] ✓ read → a.rs", "fn a() {}"]);
    Ok(())
}

/// The nameless fallback survives: a call with no tool name renders its derived
/// call line alone, with no leading space.
#[test]
fn test_renderer_backend_tool_nameless_fallback() -> Result<()> {
    // -- Setup & Fixtures: a name the render table does not know, so the call
    // line is the generic summary of the raw arguments.
    let nameless = tool_entry("", "a.rs", None);

    // -- Exec
    let rows = render(&nameless, 40, false);

    // -- Check
    assert_eq!(rows, ["[tool] ✓ → a.rs"]);
    Ok(())
}

/// The notice prefix follows the notice kind; a task line carries the
/// compaction prefix and its status indicator; the banner carries none.
#[test]
fn test_renderer_backend_task_notice_and_banner_prefixes() -> Result<()> {
    // -- Setup & Fixtures
    let compaction = task_entry("auto", ItemStatus::Done);
    let system = notice_entry(NoticeKind::System, "transcript is short");
    let banner = TranscriptEntry::Banner(BannerEntry {
        text: "nu-agent".to_string(),
    });

    // -- Exec
    let compaction_rows = render(&compaction, 40, false);
    let system_rows = render(&system, 40, false);
    let banner_rows = render(&banner, 40, false);

    // -- Check
    assert_eq!(compaction_rows, ["[compaction] ✓ Compaction · auto"]);
    assert_eq!(system_rows, ["[system] transcript is short"]);
    assert_eq!(banner_rows, ["nu-agent"]);
    Ok(())
}

// ---------------------------------------------------------------------------
// Indicator clock
// ---------------------------------------------------------------------------

/// The in-progress indicator is the shared `ItemStatus` method's output and it
/// animates across 100 ms.
#[test]
fn test_renderer_backend_indicator_animates_with_the_clock() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry_with_status(ItemStatus::InProgress, "t", "t", None);

    // -- Exec
    let first = render_at(&entry, 0);
    let second = render_at(&entry, 100);

    // -- Check
    assert_eq!(first, ["[tool] ⠋ t → t"]);
    assert_eq!(
        second,
        [format!(
            "[tool] {} t → t",
            ItemStatus::InProgress.indicator_char(100)
        )]
    );
    assert_ne!(first, second, "the indicator must animate across 100 ms");
    Ok(())
}

// ---------------------------------------------------------------------------
// Color gate
// ---------------------------------------------------------------------------

/// With color off every gallery entry renders without an escape code.
#[test]
fn test_renderer_backend_color_off_emits_no_escape_codes() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;

    // -- Exec & Check
    for sample in Gallery::samples() {
        for row in render(&sample.entry, width, false) {
            assert!(
                !row.contains('\x1b'),
                "{} renders plain: {row:?}",
                sample.name
            );
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Frame accounting
// ---------------------------------------------------------------------------

/// `measure` reports exactly the rows `render` writes, for every family.
#[test]
fn test_renderer_backend_measure_matches_rendered_rows() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;

    // -- Exec & Check
    for sample in Gallery::samples() {
        let backend = TtyBackend::new(true);
        let measured = backend.measure(&sample.entry, width);
        let mut painting = TtyBackend::new(true);
        painting.render(
            &sample.entry,
            RowRect::new(0, width, measured),
            &Theme::default(),
        );
        assert_eq!(
            painting.line_count(),
            measured,
            "measure and render must agree for {}",
            sample.name
        );
        assert!(measured > 0, "{} renders at least one row", sample.name);
    }
    Ok(())
}

/// A non-zero rect row pads the output so the entry lands on its planned row.
#[test]
fn test_renderer_backend_render_positions_at_rect_row() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message_entry(MessageRole::User, "row three");
    let mut backend = TtyBackend::new(false);

    // -- Exec
    backend.render(&entry, RowRect::new(2, 40, 1), &Theme::default());

    // -- Check
    assert_eq!(backend.line_count(), 3);
    assert_eq!(backend.output(), ["", "", "[user] row three"]);
    assert_eq!(backend.to_text(), "\n\n[user] row three");

    // -- Exec: clear drops every row.
    backend.clear();

    // -- Check
    assert_eq!(backend.line_count(), 0);
    assert!(backend.output().is_empty());
    Ok(())
}

// ---------------------------------------------------------------------------
// Diff band
// ---------------------------------------------------------------------------

/// A diff body row carries the theme's band as a background SGR while each of
/// its spans keeps its own foreground: the gutter's dim attribute and muted
/// color ride in the same escape as the band. A structure row and a context row
/// carry no band — this surface has no context tint to paint.
#[test]
fn test_renderer_backend_diff_body_rows_carry_the_theme_band() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let entry = diff_tool_entry(DIFF_BODY);

    // -- Exec
    let plain = render_themed(&entry, 60, false, &theme);
    let styled = render_themed(&entry, 60, true, &theme);

    // -- Check
    let mut bars = Vec::new();
    for (plain_row, styled_row) in plain.iter().zip(&styled) {
        if !plain_row.contains('│') {
            assert!(
                !styled_row.contains("48;2;"),
                "structure row {plain_row:?} carries no band"
            );
            continue;
        }
        let band = match plain_row.chars().next() {
            Some('-') => band_of(theme.diff_remove_bg),
            Some('+') => band_of(theme.diff_add_bg),
            Some(' ') => {
                assert!(
                    !styled_row.contains("48;2;"),
                    "context row keeps the terminal background: {styled_row:?}"
                );
                continue;
            }
            other => return Err(format!("unexpected diff row prefix {other:?}").into()),
        };
        assert!(
            styled_row.contains(&band),
            "diff body row carries {band:?}: {styled_row:?}"
        );
        assert!(
            styled_row.contains(&gutter_escape(&theme, &band)),
            "the gutter keeps its dim attribute and muted foreground: {styled_row:?}"
        );
        bars.push(band);
    }
    assert_eq!(
        bars.len(),
        2,
        "the fixture carries one added and one removed row"
    );
    Ok(())
}

/// Every wrapped row of a tinted diff line carries the band, not only the row
/// the gutter sits on.
#[test]
fn test_renderer_backend_wrapped_diff_rows_all_carry_the_band() -> Result<()> {
    // -- Setup & Fixtures: the added row closes the diff, so every row after it
    // is that line's own continuation.
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let entry = diff_tool_entry("@@ -1 +1 @@\n+added line that runs well past the width");

    // -- Exec
    let plain = render_themed(&entry, 20, false, &theme);
    let styled = render_themed(&entry, 20, true, &theme);

    // -- Check
    let first = plain
        .iter()
        .position(|row| row.starts_with('+') && !row.starts_with("+++"))
        .ok_or("the added row renders")?;
    let wrapped = plain.len() - first;
    assert!(wrapped > 1, "the added row wraps: {plain:?}");
    let band = band_of(theme.diff_add_bg);
    for row in styled.iter().skip(first) {
        assert!(
            row.contains(&band),
            "every wrapped row carries {band:?}: {row:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Call line
// ---------------------------------------------------------------------------

/// A call the drawer rails draws the identity alone on the ANSI call line, the
/// same text the plain backend draws: no surface appends the arguments summary
/// the rail replaces.
#[test]
fn test_renderer_backend_identity_rail_matches_the_plain_call_line() -> Result<()> {
    // -- Setup & Fixtures: a tool of no tailored kind — it has no call line of
    // its own — whose display takes the rail's place.
    let entry = tool_entry(
        "plugin_tool",
        r#"{"path":"a.rs"}"#,
        Some(plain_display("body")),
    );

    // -- Exec
    let tty = render(&entry, 40, false);
    let plain = plain_rows(&entry, 40);
    let call_line = tty
        .first()
        .ok_or("the entry renders")?
        .strip_prefix("[tool] ✓ ")
        .ok_or("the call row carries the tool decoration")?;

    // -- Check
    assert_eq!(call_line, "plugin_tool");
    assert_eq!(Some(call_line), plain.first().map(String::as_str));
    assert_eq!(tty.get(1), Some(&"body".to_string()));
    Ok(())
}

/// A call with no display keeps the name and the call line it derived from its
/// own arguments, so the rail change leaves the unriled case untouched.
#[test]
fn test_renderer_backend_call_without_a_display_keeps_its_arguments() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry("plugin_tool", r#"{"path":"a.rs"}"#, None);

    // -- Exec
    let rows = render(&entry, 40, false);

    // -- Check
    assert_eq!(rows, ["[tool] ✓ plugin_tool → {\"path\":\"a.rs\"}"]);
    Ok(())
}

// ---------------------------------------------------------------------------
// Wrap parity
// ---------------------------------------------------------------------------

/// A content line wider than the rect breaks at the plain backend's points: the
/// TTY's rows, decoration stripped, are the plain backend's rows.
#[test]
fn test_renderer_backend_wrap_parity_with_plain_backend() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message_entry(MessageRole::User, "alpha beta gamma delta");
    let width = 12;

    // -- Exec
    let plain = plain_rows(&entry, width);
    let rows = render(&entry, width, false);
    let first = rows.first().ok_or("first row")?;
    let mut stripped = vec![
        first
            .strip_prefix("[user] ")
            .ok_or("user prefix")?
            .to_string(),
    ];
    stripped.extend(rows.iter().skip(1).cloned());

    // -- Check
    assert_eq!(stripped, plain);
    assert_eq!(plain, ["alpha beta", "gamma delta"]);
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One diff: a file header, a hunk header, and the three body rows — context,
/// removed, added.
const DIFF_BODY: &str = "\
--- a/sample
+++ b/sample
@@ -1,2 +1,2 @@
 context one
-removed line
+added line";

fn render(entry: &TranscriptEntry, width: usize, use_color: bool) -> Vec<String> {
    render_themed(entry, width, use_color, &Theme::default())
}

fn render_themed(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let mut backend = TtyBackend::new(use_color);
    let rows = backend.measure(entry, width);
    backend.render(entry, RowRect::new(0, width, rows), theme);
    backend.output().to_vec()
}

/// The background SGR run a color paints.
fn band_of(color: Color) -> String {
    format!("48;2;{};{};{}", color.r, color.g, color.b)
}

/// The escape a muted span opens under `band`: its dim attribute and its
/// foreground color before the band.
fn gutter_escape(theme: &Theme, band: &str) -> String {
    format!(
        "\x1b[2;38;2;{};{};{};{band}m",
        theme.muted.r, theme.muted.g, theme.muted.b
    )
}

fn diff_tool_entry(content: &str) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"path":"sample"}"#,
        ),
        preview: None,
        result: Some(Display {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Diff {
                    language: "diff".to_string(),
                    path: "sample".to_string(),
                },
                content: content.to_string(),
                stats: None,
            }],
        }),
        status: ItemStatus::Done,
        elapsed_millis: None,
    })
}

fn render_at(entry: &TranscriptEntry, now_millis: u128) -> Vec<String> {
    let mut backend = TtyBackend::new(false).with_now_millis(now_millis);
    let rows = backend.measure(entry, 40);
    backend.render(entry, RowRect::new(0, 40, rows), &Theme::default());
    backend.output().to_vec()
}

fn plain_rows(entry: &TranscriptEntry, width: usize) -> Vec<String> {
    let mut backend = PlainBackend::default();
    let rows = backend.measure(entry, width);
    backend.render(entry, RowRect::new(0, width, rows), &Theme::default());
    backend.output().to_vec()
}

fn message_entry(role: MessageRole, markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn tool_entry(name: &str, arguments: &str, preview: Option<Display>) -> TranscriptEntry {
    tool_entry_with_status(ItemStatus::Done, name, arguments, preview)
}

fn tool_entry_with_status(
    status: ItemStatus,
    name: &str,
    arguments: &str,
    preview: Option<Display>,
) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName(name.to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            arguments,
        ),
        preview,
        result: None,
        status,
        elapsed_millis: None,
    })
}

fn task_entry(summary: &str, status: ItemStatus) -> TranscriptEntry {
    TranscriptEntry::Task(TaskEntry {
        name: "Compaction".to_string(),
        summary: summary.to_string(),
        status,
    })
}

fn notice_entry(kind: NoticeKind, text: &str) -> TranscriptEntry {
    TranscriptEntry::Notice(NoticeEntry {
        kind,
        text: text.to_string(),
    })
}

fn plain_display(content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Plain,
            content: content.to_string(),
            stats: None,
        }],
    }
}

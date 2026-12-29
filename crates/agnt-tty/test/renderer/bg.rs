//! The background goldens: every row the record-driven backend paints carries a
//! background, and it is the theme slot the render-side row model named.
//!
//! The theme here gives each surface its own value, so a row's paint names the
//! slot it took. The rows themselves are the drawer's: the surface is a fact of
//! the projection, and the drawer resolves it through the one style arm.

use agnt_render::transcript::entry::{
    BannerEntry, MessageEntry, NoticeEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use agnt_render::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, NoticeKind, ToolName,
};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Color, Theme};
use agnt_runtime::protocol::events::ToolCall;

use super::support::{bg_runs, call_row_count, paint};

// ---------------------------------------------------------------------------
// The user turn
// ---------------------------------------------------------------------------

/// WHEN a user turn paints, THEN every one of its rows SHALL carry the user
/// surface — the gutter's cells included, because the head is part of the row.
#[test]
fn test_renderer_bg_user_turn_rows_carry_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let surface = band_of(theme.user_surface);
    let entry = message_entry(MessageRole::User, "what changed in the render loop?");

    // -- Exec
    let rows = render_themed(&entry, 40, true, &theme);

    // -- Check
    assert!(!rows.is_empty(), "the turn paints rows");
    for row in &rows {
        for run in bg_runs(row) {
            assert_eq!(run, surface, "row carries the user surface: {row:?}");
        }
        let head_escape = row.split('m').next().unwrap_or_default();
        assert!(
            head_escape.contains(surface.as_str()),
            "the head is a cell of the row: {row:?}"
        );
    }
    Ok(())
}

/// WHEN a user turn carries a blank line, THEN the row it takes SHALL carry the
/// user surface: a row with no word is still a row of the block.
#[test]
fn test_renderer_bg_blank_prose_rows_carry_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let entry = message_entry(MessageRole::User, "first\n\nthird");

    // -- Exec
    let rows = render_themed(&entry, 40, true, &theme);

    // -- Check
    assert_rows_carry(&rows, &[band_of(theme.user_surface)]);
    // The block opens on its own margin, so the prose starts one row down.
    let blank = rows.get(2).ok_or("the blank line takes a row")?;
    let text = strip_ansi(blank);
    assert!(
        text.ends_with(&" ".repeat(36)),
        "the blank row is cells on the user surface: {blank:?}"
    );
    Ok(())
}

/// WHEN assistant prose paints, THEN its rows SHALL carry the pane's base and
/// no surface: the pane paints prose untinted.
#[test]
fn test_renderer_bg_assistant_rows_carry_the_base() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let entry = message_entry(MessageRole::Assistant, "the seam resolves one slot");

    // -- Exec
    let rows = render_themed(&entry, 40, true, &theme);

    // -- Check
    assert_rows_carry(&rows, &[band_of(theme.base)]);
    Ok(())
}

// ---------------------------------------------------------------------------
// The banded display
// ---------------------------------------------------------------------------

/// WHEN a banded display paints, THEN its rows SHALL carry the code surface and
/// its call row SHALL carry the pane's base: the band starts under the card.
#[test]
fn test_renderer_bg_banded_display_rows_carry_the_code_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let entry = tool_entry("code_display", Some(code_display("let a = 1;\nlet b = 2;")));

    // -- Exec
    let rows = render_themed(&entry, 40, true, &theme);

    // -- Check
    let body = &rows[1..];
    assert!(!body.is_empty(), "the band paints rows: {rows:?}");
    assert_rows_carry(&rows[..1], &[band_of(theme.base)]);
    assert_rows_carry(body, &[band_of(theme.code_surface)]);
    Ok(())
}

/// WHEN a display does not band, THEN its rows SHALL carry the pane's base: a
/// plain section reads as prose and names no surface.
#[test]
fn test_renderer_bg_plain_display_rows_carry_the_base() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let entry = tool_entry("read", Some(plain_display("seam 2 now plans the gaps")));

    // -- Exec
    let rows = render_themed(&entry, 40, true, &theme);

    // -- Check
    assert_rows_carry(&rows, &[band_of(theme.base)]);
    Ok(())
}

/// WHEN a diff display paints, THEN each body row SHALL carry its add or remove
/// tint, and every other row of the band SHALL carry the code surface: the tint
/// is layered over the surface, exactly as the pane layers it.
#[test]
fn test_renderer_bg_diff_rows_carry_their_tint_over_the_surface() -> Result<()> {
    // -- Setup & Fixtures: rows short enough to stay on one terminal row.
    let theme = slots_theme();
    let entry = tool_entry(
        "edit",
        Some(diff_display("@@ -1,2 +1,2 @@\n ctx\n-old\n+new")),
    );
    let plain = render_themed(&entry, 40, false, &theme);
    let rows = render_themed(&entry, 40, true, &theme);
    let add = band_of(theme.diff_add_bg);
    let remove = band_of(theme.diff_remove_bg);
    let code = band_of(theme.code_surface);
    let call_count = call_row_count(&entry);

    // -- Exec & Check
    let call_row = rows.first().ok_or("the call row opens the entry")?;
    assert!(
        bg_runs(call_row)
            .iter()
            .all(|run| *run == band_of(theme.base)),
        "the call row sits on the pane's base: {call_row:?}"
    );
    for (plain_row, row) in plain.iter().zip(&rows).skip(call_count) {
        let body = plain_row.trim_start();
        let expected = if body.starts_with('+') && !body.starts_with("+++ ") {
            &add
        } else if body.starts_with('-') && !body.starts_with("--- ") {
            &remove
        } else {
            &code
        };
        let runs = bg_runs(row);
        assert!(!runs.is_empty(), "every row paints a surface: {row:?}");
        assert!(
            runs.iter().all(|run| run == expected),
            "row paints {expected} only: {row:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The other families
// ---------------------------------------------------------------------------
/// WHEN a notice, a banner, or a task line paints, THEN its rows SHALL carry the
/// pane's base and no surface of their own.
#[test]
fn test_renderer_bg_flat_families_carry_the_base() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let base = band_of(theme.base);
    let entries = [
        TranscriptEntry::Notice(NoticeEntry {
            kind: NoticeKind::System,
            text: "Compaction skipped: transcript is short".to_string(),
        }),
        TranscriptEntry::Banner(BannerEntry {
            text: "nu-agent".to_string(),
        }),
        TranscriptEntry::Task(TaskEntry {
            name: "Compaction".to_string(),
            summary: "auto".to_string(),
            status: ItemStatus::Done,
        }),
    ];

    // -- Exec & Check
    for entry in &entries {
        let rows = render_themed(entry, 40, true, &theme);
        assert_rows_carry(&rows, std::slice::from_ref(&base));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Colors off
// ---------------------------------------------------------------------------

/// WHEN colors are off, THEN no row SHALL carry an escape, and stripping the
/// color-on rows SHALL return exactly those rows.
///
/// The cells a surface paints past a row's last word are the surface's, not the
/// row's text, so the comparison drops a row's trailing blanks: with colors off
/// there are no cells to paint and the row stays the words it says.
#[test]
fn test_renderer_bg_no_color_emits_no_escape() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let samples = [
        message_entry(MessageRole::User, "a prompt"),
        message_entry(MessageRole::Assistant, "an answer"),
        tool_entry("code_display", Some(code_display("let a = 1;"))),
        tool_entry("edit", Some(diff_display("@@ -1 +1 @@\n-old\n+new"))),
        tool_entry("read", Some(plain_display("a plain body"))),
    ];

    // -- Exec & Check
    for entry in &samples {
        let plain = render_themed(entry, 40, false, &theme);
        let styled = render_themed(entry, 40, true, &theme);
        for row in &plain {
            assert!(!row.contains('\x1b'), "no escape without color: {row:?}");
        }
        let stripped: Vec<String> = styled
            .iter()
            .map(|row| strip_ansi(row).trim_end().to_string())
            .collect();
        let words: Vec<String> = plain.iter().map(|row| row.trim_end().to_string()).collect();
        assert_eq!(stripped, words, "the escapes are the only difference");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A theme whose surfaces each carry their own value, so a row's paint names the
/// slot it took rather than a shade two slots happen to share.
fn slots_theme() -> Theme {
    Theme {
        base: rgb(1, 1, 1),
        user_surface: rgb(10, 10, 10),
        code_surface: rgb(20, 20, 20),
        diff_add_bg: rgb(30, 30, 30),
        diff_remove_bg: rgb(31, 31, 31),
        ..Theme::default()
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b }
}

fn band_of(color: Color) -> String {
    format!("48;2;{};{};{}", color.r, color.g, color.b)
}

/// The entry's rows at `width`, drawn by one backend.
fn render_themed(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    paint(entry, width, false, 0, use_color, theme)
}

/// Assert every row paints one of `allowed` and nothing else.
fn assert_rows_carry(rows: &[String], allowed: &[String]) {
    assert!(!rows.is_empty(), "the entry paints rows");
    for row in rows {
        let runs = bg_runs(row);
        assert!(!runs.is_empty(), "every row paints a surface: {row:?}");
        for run in runs {
            assert!(
                allowed.contains(&run),
                "row paints {run:?}, one of {allowed:?}: {row:?}"
            );
        }
    }
}

/// Drop ANSI escape sequences: an escape starts at `\x1b` and ends at the first
/// byte in the CSI final-byte range.
fn strip_ansi(text: &str) -> String {
    let mut stripped = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) && next != '[' {
                    break;
                }
            }
        } else {
            stripped.push(ch);
        }
    }
    stripped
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

fn tool_entry(name: &str, display: Option<Display>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName(name.to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"path":"a.rs"}"#,
        ),
        preview: display,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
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

fn code_display(content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Code {
                language: "nu".to_string(),
            },
            content: content.to_string(),
            stats: None,
        }],
    }
}

fn diff_display(content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Diff {
                language: "diff".to_string(),
                path: "a.rs".to_string(),
            },
            content: content.to_string(),
            stats: None,
        }],
    }
}

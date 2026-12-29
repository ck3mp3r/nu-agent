use crate::backend::RowRect;
use crate::gallery::Gallery;
use crate::plain::PlainBackend;
use crate::planner::{EntryFamily, PlannedItem};
use crate::theme::Theme;
use crate::transcript::entry::{MessageEntry, ToolEntry, TranscriptEntry};
use crate::transcript::ir::{ContentKind, Display, DisplaySection, MessageRole, ToolName};
use crate::transcript::render::{FamilyRender, RowContext};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::ToolCall;

use crate::backend::TranscriptBackend;

// ---------------------------------------------------------------------------
// Flat output
// ---------------------------------------------------------------------------

/// The plain backend writes the content text alone: no lane marker, no rail,
/// no leading pad. A user block's own margin rows paint as blank rows, the one
/// row shape the flat output has for them.
#[test]
fn test_plain_backend_renders_flat_text() -> Result<()> {
    // -- Setup & Fixtures
    let entry = user_entry("Hello there");
    let planned = planned(&entry, EntryFamily::User, 40);
    let mut backend = PlainBackend::default();

    // -- Exec
    backend.paint_item(&planned, &Theme::default());

    // -- Check
    assert_eq!(backend.output(), ["", "Hello there", ""]);
    for line in backend.output() {
        assert!(
            !line.starts_with('⚙') && !line.starts_with('╎') && !line.starts_with('·'),
            "no lane marker in {line:?}"
        );
        assert!(!line.starts_with(' '), "no leading pad in {line:?}");
    }
    Ok(())
}

/// A tool entry is its call rows, the band's two margin rows and the preview
/// content between them — the band's margins are the entry's own rows.
#[test]
fn test_plain_backend_tool_renders_call_line_and_preview() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry("a.rs", code_display());
    let planned = planned(&entry, EntryFamily::ToolCard, 40);
    let mut backend = PlainBackend::default();

    // -- Exec
    backend.paint_item(&planned, &Theme::default());

    // -- Check
    assert_eq!(backend.output(), ["read", "→ a.rs", "", "fn a() {}", ""]);
    Ok(())
}

/// WHEN a call whose rail would be the raw-arguments summary carries content,
/// THE row SHALL drop the summary span: the rail is the tool's name alone and
/// the card sits under it.
#[test]
fn test_plain_backend_identity_rail_replaces_the_summary() -> Result<()> {
    // -- Setup & Fixtures
    let entry = plugin_entry(Some(code_display()));
    let planned = planned(&entry, EntryFamily::ToolCard, 40);
    let mut backend = PlainBackend::default();

    // -- Exec
    backend.paint_item(&planned, &Theme::default());

    // -- Check: no arrow, no arguments text — the name, the band's two margin
    // rows, and the card's rows between them.
    assert_eq!(backend.output(), ["write_diagram", "", "fn a() {}", ""]);
    Ok(())
}

/// WHEN a settled plugin call carries a measure, THEN the plain row SHALL carry
/// the measure behind the identity rail's bullet.
#[test]
fn test_plain_backend_row_carries_the_measure_tail() -> Result<()> {
    // -- Setup & Fixtures
    let mut entry = plugin_entry(Some(code_display()));
    let TranscriptEntry::Tool(tool) = &mut entry else {
        return Err("entry must be a tool entry".into());
    };
    tool.elapsed_millis = Some(1_240);
    let planned = planned(&entry, EntryFamily::ToolCard, 40);
    let mut backend = PlainBackend::default();

    // -- Exec
    backend.paint_item(&planned, &Theme::default());

    // -- Check
    assert_eq!(
        backend.output(),
        ["write_diagram · ⏱ 1.2s", "", "fn a() {}", ""],
        "the plain baseline row carries the measure tail"
    );
    Ok(())
}

/// WHEN the same call carries no content, THE rows SHALL keep the summary span:
/// the rail is where its arguments have to show, and a rail with no body under
/// it splits so the arguments sit on their own row.
#[test]
fn test_plain_backend_previewless_plugin_keeps_the_summary() -> Result<()> {
    // -- Setup & Fixtures
    let entry = plugin_entry(None);
    let planned = planned(&entry, EntryFamily::Tool, 40);
    let mut backend = PlainBackend::default();

    // -- Exec
    backend.paint_item(&planned, &Theme::default());

    // -- Check: the name alone on the first row, the arrowed payload under it.
    assert_eq!(
        backend.output(),
        ["write_diagram", r#"→ {"content":"graph TD"}"#]
    );
    Ok(())
}

/// The rows a planned item carries are exactly the rows the backend paints, for
/// every family.
#[test]
fn test_plain_backend_paints_the_rows_it_is_handed() -> Result<()> {
    // -- Exec & Check
    for sample in Gallery::samples() {
        let width = Gallery::WIDTH;
        let planned = planned(&sample.entry, sample.family, width);
        let rows = planned.rows.len();
        let mut painting = PlainBackend::default();
        painting.paint_item(&planned, &Theme::default());
        assert_eq!(
            painting.line_count(),
            rows,
            "the painted rows are the item's rows for {}",
            sample.name
        );
        assert!(rows > 0, "{} renders at least one row", sample.name);
    }
    Ok(())
}

/// Long text wraps at the row's own lane budget — the width less the lane's
/// head and the right margin — and every row fits.
#[test]
fn test_plain_backend_wraps_to_width() -> Result<()> {
    // -- Setup & Fixtures
    let entry = user_entry("alpha beta gamma delta");
    let width = 12;
    let planned = planned(&entry, EntryFamily::User, width);
    let mut backend = PlainBackend::default();

    // -- Exec
    backend.paint_item(&planned, &Theme::default());

    // -- Check
    assert_eq!(
        backend.output(),
        ["", "alpha", "beta", "gamma", "delta", ""]
    );
    for line in backend.output() {
        assert!(line.chars().count() <= width, "{line:?} fits {width}");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One planned block carrying `entry`'s rows at `width`.
fn planned(entry: &TranscriptEntry, family: EntryFamily, width: usize) -> PlannedItem {
    let rows = entry.rows(&RowContext::new(width, false, 0));
    PlannedItem {
        index: 0,
        entry: Some(family),
        rect: RowRect::new(0, width, rows.len()),
        rows,
    }
}

fn user_entry(markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn tool_entry(path: &str, preview: Display) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("read".to_string()),
            agnt_kernel::ToolSource::Unknown,
            format!(r#"{{"path":"{path}"}}"#),
        ),
        preview: Some(preview),
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

/// A plugin call: a tool from the open set, so its rail would be the raw
/// arguments summary. `preview` is the content the producer shipped, if any.
fn plugin_entry(preview: Option<Display>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("write_diagram".to_string()),
            agnt_kernel::ToolSource::Unknown,
            r#"{"content":"graph TD"}"#,
        ),
        preview,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

fn code_display() -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Code {
                language: "rust".to_string(),
            },
            content: "fn a() {}".to_string(),
            stats: None,
        }],
    }
}

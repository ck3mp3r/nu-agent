//! TtyBackend tests: the per-family prefixes, the status indicator's clock, and
//! the color gate.

use agnt_render::Gallery;
use agnt_render::transcript::entry::{BannerEntry, TranscriptEntry};
use agnt_render::transcript::ir::{MessageRole, NoticeKind};
use agnt_render::transcript::renderer::ItemStatus;

use super::support::{
    message_entry, notice_entry, plain_display, render, render_at, task_entry, tool_entry,
    tool_entry_with_status,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Family decoration
// ---------------------------------------------------------------------------

/// The user block opens on its own bled rail row, then carries the `[user] `
/// prefix on its prose row; the assistant turn carries neither.
#[test]
fn test_renderer_backend_message_role_decides_the_prefix() -> Result<()> {
    // -- Setup & Fixtures
    let user = message_entry(MessageRole::User, "hello");
    let assistant = message_entry(MessageRole::Assistant, "hi");

    // -- Exec
    let user_rows = render(&user, 40, false);
    let assistant_rows = render(&assistant, 40, false);

    // -- Check
    assert_eq!(user_rows, ["╎ ", "╎ hello", "╎ "]);
    assert_eq!(assistant_rows, ["  hi"]);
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

    // -- Check: the tailored rail splits into the name row and the arrowed
    // payload under it, and the supplied body keeps its rows below.
    assert_eq!(rows, ["  ⚙ ✓ read", "    → a.rs", "    fn a() {}"]);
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
    assert_eq!(rows, ["  ⚙ ✓ → a.rs"]);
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
    assert_eq!(compaction_rows, ["  ≡ ✓ Compaction · auto"]);
    assert_eq!(system_rows, ["  · transcript is short"]);
    assert_eq!(banner_rows, [format!("{}{}", " ".repeat(18), "nu-agent")]);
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
    assert_eq!(first, ["  ⚙ ⠋ t", "    → t"]);
    assert_eq!(
        second,
        [
            format!("  ⚙ {} t", ItemStatus::InProgress.indicator_char(100)),
            "    → t".to_string()
        ]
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

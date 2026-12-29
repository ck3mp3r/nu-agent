//! The tool family's row stream: the card a call carries, and the band its
//! display opens onto.

use crate::catalog::LaneKind;
use crate::tool_view::ToolView;
use crate::transcript::entry::{MessageEntry, ToolEntry, TranscriptEntry};
use crate::transcript::ir::{ContentKind, Display, DisplaySection, MessageRole, RowSurface};
use crate::transcript::render::{FamilyRender, RowContext};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{ToolCall, ToolSource};

pub(crate) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The width every case shapes its rows at.
const WIDTH: usize = 40;

/// The diff the card proposes and the call makes.
const DIFF: &str = "--- a/src/render.rs\n+++ b/src/render.rs\n@@ -1 +1 @@\n-old\n+new\n";

// ---------------------------------------------------------------------------
// The band's close
// ---------------------------------------------------------------------------

/// WHEN a tool card's preview bands and its completion body names no surface,
/// THEN the block SHALL close on one blank row of the band's surface: the card
/// opened that band, and the completion that replaced the body does not take the
/// close away.
#[test]
fn test_render_tool_rows_keep_the_close_of_a_banded_preview() -> Result<()> {
    // -- Setup & Fixtures: the card the gate planned, and the completion that
    // replaced its body with prose.
    let previewed = entry(Some(banded_preview()?), Some(bare_body("the edit landed")));

    // -- Exec
    let rows = previewed.rows(&RowContext::new(WIDTH, false, 0));

    // -- Check
    let last = rows.last().ok_or("the card paints rows")?;
    assert_eq!(
        last.line.surface,
        Some(RowSurface::Code),
        "the block closes on the band's surface: {rows:?}"
    );
    assert!(
        last.line.spans.is_empty(),
        "the close is a blank row: {rows:?}"
    );
    Ok(())
}

/// WHEN a card's preview bands and a completion follows, THEN the block SHALL
/// keep the close through the handover: the pending card and the settled one
/// close the same way.
#[test]
fn test_render_tool_rows_keep_the_close_through_the_handover() -> Result<()> {
    // -- Setup & Fixtures: the card alone, as the gate's beat plants it, and the
    // same card after the completion replaced its body.
    let pending = entry(Some(banded_preview()?), None);
    let settled = entry(Some(banded_preview()?), Some(bare_body("the edit landed")));

    // -- Exec
    let pending_rows = pending.rows(&RowContext::new(WIDTH, false, 0));
    let settled_rows = settled.rows(&RowContext::new(WIDTH, false, 0));

    // -- Check: the pending card closes its band, so the settled one closes it too.
    let pending_last = pending_rows.last().ok_or("the pending card paints rows")?;
    assert_eq!(
        pending_last.line.surface,
        Some(RowSurface::Code),
        "the pending card closes on the band's surface: {pending_rows:?}"
    );
    assert!(
        pending_last.line.spans.is_empty(),
        "the close is a blank row: {pending_rows:?}"
    );
    let settled_last = settled_rows.last().ok_or("the settled card paints rows")?;
    assert_eq!(
        settled_last.line.surface,
        Some(RowSurface::Code),
        "the settled card keeps the close: {settled_rows:?}"
    );
    Ok(())
}

/// WHEN a card's preview and result are both bare, THEN the card SHALL stay
/// flush: the close belongs to a band, and a card that never opened one keeps
/// none.
#[test]
fn test_render_tool_rows_stay_flush_when_no_display_bands() -> Result<()> {
    // -- Setup & Fixtures: a call whose content is prose on both faces.
    let bare = entry(
        Some(bare_body("a proposed edit")),
        Some(bare_body("the edit landed")),
    );

    // -- Exec
    let rows = bare.rows(&RowContext::new(WIDTH, false, 0));

    // -- Check
    let bands: Vec<Option<RowSurface>> = rows
        .iter()
        .filter(|row| row.line.surface.is_some())
        .map(|row| row.line.surface)
        .collect();
    assert!(bands.is_empty(), "a bare card paints no band row: {rows:?}");
    Ok(())
}

/// WHEN a settled tool entry carries a producer measure and draws no body under
/// its rail, THEN its name row SHALL carry the measure beside the name and the
/// arrowed payload SHALL sit on the row under it.
#[test]
fn test_render_tool_rows_carry_the_measure_tail() -> Result<()> {
    // -- Setup & Fixtures
    let settled = entry(None, None);

    // -- Exec
    let rows = settled.rows(&RowContext::new(80, false, 0));

    // -- Check
    let texts: Vec<String> = rows
        .iter()
        .map(|row| {
            row.line
                .spans
                .iter()
                .map(|span| span.text.as_str())
                .collect()
        })
        .collect();
    assert_eq!(
        texts,
        ["edit · ⏱ 40ms", "→ src/render.rs (diff)"],
        "the name row carries the settled measure and the payload row sits under it"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The user block's own margin
// ---------------------------------------------------------------------------

/// WHEN a user turn's rows are shaped, THEN the block SHALL open and close on its
/// own bled rail row: the margin belongs to the block, so the box is the same in
/// every position.
#[test]
fn test_render_message_rows_own_their_bled_margin() -> Result<()> {
    // -- Setup & Fixtures: the head of a list that holds nothing above it.
    let user = TranscriptEntry::Message(message(MessageRole::User, "a prompt"));

    // -- Exec
    let rows = user.rows(&RowContext::new(WIDTH, false, 0));

    // -- Check
    let first = rows.first().ok_or("the block paints rows")?;
    let last = rows.last().ok_or("the block paints rows")?;
    for (edge, row) in [("top", first), ("bottom", last)] {
        assert_eq!(row.lane, Some(LaneKind::User), "the {edge} margin's lane");
        assert_eq!(
            row.line.surface,
            Some(RowSurface::User),
            "the {edge} margin bleeds the block's surface"
        );
        assert_eq!(
            row.head.text(),
            LaneKind::User.continuation_marker(),
            "the {edge} margin carries the block's rail"
        );
        assert!(
            row.line.spans.is_empty(),
            "the {edge} margin carries no word: {row:?}"
        );
    }
    assert!(rows.len() > 2, "the prose stands between the margins");
    Ok(())
}

/// WHEN an assistant turn's rows are shaped, THEN the block SHALL carry no bled
/// margin: the user surface is the one bled box.
#[test]
fn test_render_message_rows_assistant_carries_no_margin() -> Result<()> {
    // -- Setup & Fixtures
    let assistant = TranscriptEntry::Message(message(MessageRole::Assistant, "a reply"));

    // -- Exec
    let rows = assistant.rows(&RowContext::new(WIDTH, false, 0));

    // -- Check
    assert!(
        rows.iter().all(|row| row.line.surface.is_none()),
        "an assistant block paints no margin row: {rows:?}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

/// A prose entry of `role` saying `markdown`, with no footer facts.
fn message(role: MessageRole, markdown: &str) -> MessageEntry {
    MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    }
}

/// A tool entry whose call is an `edit`, with `preview` and `result` as the case
/// gives them.
fn entry(preview: Option<Display>, result: Option<Display>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: edit_call(),
        preview,
        result,
        status: ItemStatus::Done,
        elapsed_millis: Some(40),
        requested_seconds: None,
    })
}

/// The call both faces derive from: an `edit` on one path.
fn edit_call() -> ToolCall {
    ToolCall::new("edit", ToolSource::Builtin, r#"{"path":"src/render.rs"}"#)
}

/// The card the gate plans for the call: the diff it proposes, which bands.
fn banded_preview() -> Result<Display> {
    edit_call()
        .preview_body(Some(DIFF))
        .ok_or_else(|| "an edit's card carries the proposed diff".into())
}

/// A body of plain sections: prose the completion can carry instead of a band.
fn bare_body(text: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Plain,
            content: text.to_string(),
            stats: None,
        }],
    }
}

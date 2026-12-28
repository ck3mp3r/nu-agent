//! The transcript view: what one turn's records paint, and that the paint is
//! the plain backend's content for the same entries.

use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::{DEFAULT_WIDTH, TranscriptFold, TranscriptView};
use agnt_render::catalog::{LaneKind, LaneLine};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext};
use agnt_render::{LayoutPlanner, PlainBackend, PlannedItem, RowRect, Theme, TranscriptBackend};

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The frame one turn's records paint at `width`.
fn paint(
    records: &[agnt_kernel::SessionRecord],
    width: usize,
    is_terminal: bool,
) -> Result<String> {
    let mut bytes = Vec::new();
    {
        let mut view =
            TranscriptView::new(&mut bytes, width, is_terminal, policy(), Theme::default());
        for record in records {
            view.draw(RenderInput::Record(record));
        }
        view.flush();
    }
    Ok(String::from_utf8(bytes)?)
}

// endregion: --- Fixtures

// region:    --- Paint

/// WHEN a turn paints, THEN the frame carries the transcript: the prompt row,
/// the rail, each call's line, the derived result, and the assistant prose.
#[test]
fn test_transcript_view_paint_carries_the_transcript() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();

    // -- Exec
    let frame = paint(&records, DEFAULT_WIDTH, false)?;

    // -- Check
    for expected in [
        "╎ what changed in the render loop?",
        "  ✻ ✓ Thinking · ⏱ 1.2s",
        "  ⚙ ✓ read · ⏱ 12ms",
        "    → src/plan.rs",
        "  ⚙ ✓ edit · ⏱ 40ms",
        "    → src/render.rs (diff)",
        "files=1 +1 -1",
        "  ≡ ✓ Compaction · auto",
        "the swept context",
        "  · the session is recorded",
    ] {
        assert!(
            frame.contains(expected),
            "the frame must carry {expected:?}:\n{frame}"
        );
    }
    Ok(())
}

/// WHEN thinking settles, THEN the rail draws the one-liner only: the reasoning
/// text never reaches a row.
#[test]
fn test_transcript_view_paint_draws_the_rail_alone() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();

    // -- Exec
    let frame = paint(&records, DEFAULT_WIDTH, false)?;

    // -- Check
    assert!(
        !frame.contains("the seams settled"),
        "no reasoning text: {frame}"
    );
    assert!(
        !frame.contains("weighing the seams"),
        "no streamed reasoning: {frame}"
    );
    Ok(())
}

/// WHEN the run has no terminal, THEN the frame carries the content alone: no
/// escape sequence and no live row.
#[test]
fn test_transcript_view_paint_without_a_terminal_is_plain() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();

    // -- Exec
    let piped = paint(&records, DEFAULT_WIDTH, false)?;

    // -- Check
    assert!(
        !piped.contains('\x1b'),
        "a piped run writes no escape: {piped:?}"
    );
    assert!(
        piped.contains("what changed in the render loop?"),
        "the degraded frame keeps the transcript: {piped}"
    );
    Ok(())
}

// endregion:    --- Paint

// region:    --- Parity

/// WHEN the same entries render through the view and the plain backend, THEN
/// their content matches row for row: the view adds decoration, never content.
#[test]
fn test_transcript_view_rows_match_the_plain_baseline() -> Result<()> {
    // -- Setup & Fixtures
    let records = turn_records();
    let width = DEFAULT_WIDTH;

    // -- Exec
    let (rows, fold) = view_rows(&records, width)?;
    let plan = LayoutPlanner::plan(fold.manager(), &RowContext::new(width, false, 0));

    // -- Check: every entry's own rows carry the plain backend's content, row for
    // row — the block's top rail is the pane's spacing row above the entry, never
    // a row the entry draws for itself.
    for planned in plan.items.iter().filter(|item| item.entry.is_some()) {
        let entry = fold.entry(planned.index).ok_or("planned index in range")?;
        let start = planned.rect.row;
        let end = start.saturating_add(planned.rect.rows);
        let painted = rows.get(start..end).ok_or("the entry's rows")?;
        let mut stripped = Vec::with_capacity(painted.len());
        for (index, row) in painted.iter().enumerate() {
            stripped.push(strip_decoration(entry, index, row)?);
        }
        assert_eq!(
            stripped,
            plain_rows(entry, width),
            "the view's content is the plain backend's rows"
        );
    }
    Ok(())
}

// endregion: --- Parity

// region: --- Live row

/// WHEN a call whose rail carries no body runs, THEN the live row the surface
/// keeps is that call's two rows: the name under the running glyph, and the
/// arrowed payload in the status column under it.
#[test]
fn test_transcript_view_live_row_splits_the_call_rail() -> Result<()> {
    // -- Setup & Fixtures
    let mut view =
        TranscriptView::new(Vec::new(), DEFAULT_WIDTH, false, policy(), Theme::default());

    // -- Exec
    view.draw(RenderInput::Record(&tool_started(&read_call())));
    let rows = view.live_row().ok_or("the running call draws a live row")?;

    // -- Check: the glyph animates off the clock, so the name row is read by its
    // head and its own word, and the payload row by the column it opens on.
    let name = rows
        .first()
        .ok_or("the live row opens on the call's name")?;
    assert!(
        name.starts_with("  ⚙ ") && name.ends_with(" read"),
        "the live row's first row is the call's name under the running glyph: {name:?}"
    );
    assert_eq!(
        rows.get(1).map(String::as_str),
        Some("    → src/plan.rs"),
        "the arrowed payload opens in the status column under the name"
    );
    Ok(())
}

// endregion: --- Live row

// region:    --- Test Support

/// The view's painted rows and the fold they were painted from.
fn view_rows(
    records: &[agnt_kernel::SessionRecord],
    width: usize,
) -> Result<(Vec<String>, TranscriptFold)> {
    let mut view = TranscriptView::new(Vec::new(), width, false, policy(), Theme::default());
    let mut fold = TranscriptFold::default();
    for record in records {
        view.draw(RenderInput::Record(record));
        fold.fold(record);
    }
    Ok((view.rows(), fold))
}

/// The entry's rows through the plain backend, at the same width: the baseline
/// carries the content and no decoration.
fn plain_rows(entry: &TranscriptEntry, width: usize) -> Vec<String> {
    let rows = entry.rows(&RowContext::new(width, false, 0));
    let planned = PlannedItem {
        index: 0,
        entry: None,
        rect: RowRect::new(0, width, rows.len()),
        rows,
    };
    let mut backend = PlainBackend::default();
    backend.paint_item(&planned, &Theme::default());
    backend.output().to_vec()
}

/// Drop the row's own head: the lane's row-0 head on the first row, its
/// continuation head below it, and nothing from a blank padding row.
fn strip_decoration(entry: &TranscriptEntry, index: usize, row: &str) -> Result<String> {
    if row.is_empty() {
        return Ok(String::new());
    }
    let lane = LaneLine::new(LaneKind::of_entry(entry));
    let glyph = status_glyph(entry);
    let head = lane.head(glyph, index > 0).text();
    row.strip_prefix(head.as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("row {row:?} must start with {head:?}").into())
}

/// The status glyph the entry's lane draws on its first row at the pinned clock.
fn status_glyph(entry: &TranscriptEntry) -> Option<&'static str> {
    match entry {
        TranscriptEntry::Tool(tool) => Some(tool.status.indicator_char(0)),
        TranscriptEntry::Task(task) => Some(task.status.indicator_char(0)),
        TranscriptEntry::Reasoning(reasoning) => Some(reasoning.status.indicator_char(0)),
        TranscriptEntry::Message(_) | TranscriptEntry::Notice(_) | TranscriptEntry::Banner(_) => {
            None
        }
    }
}

// endregion: --- Test Support

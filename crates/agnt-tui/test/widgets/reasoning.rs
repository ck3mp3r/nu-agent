//! The reasoning rail: the one-liner, its elapsed measure, the withheld
//! placeholder, and the inline expansion that re-flows the entry.

use super::support::*;

use agnt_render::RowRect;
use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::renderer::ItemStatus;

use crate::widgets::RatatuiBackend;

/// A settled rail carrying `text`, measured `elapsed_millis`.
fn reasoning_entry(
    text: Option<&str>,
    redacted: bool,
    elapsed_millis: Option<u64>,
) -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: text.map(str::to_string),
        redacted,
        elapsed_millis,
    })
}

/// Render `entry` with the rail expansion the surface holds, returning the
/// backend and the block's row count.
fn render_with(entry: &TranscriptEntry, expanded: bool) -> Result<(RatatuiBackend, usize)> {
    use agnt_render::TranscriptBackend;
    use agnt_render::transcript::render::{FamilyRender, RowContext};

    let width = usize::from(WIDTH);
    let rows = entry.rows(&RowContext::new(width, expanded, 0));
    let count = rows.len();
    let block = agnt_render::planner::PlannedItem {
        index: 0,
        entry: Some(agnt_render::planner::EntryFamily::of(entry)),
        rect: RowRect::new(0, width, count),
        rows,
    };
    let mut backend = blank_backend();
    backend.paint_item(&block, &test_theme());
    Ok((backend, count))
}

/// WHEN a rail settles, THE one-liner SHOWS the name and the call's elapsed
/// thinking time, and nothing of the text; a withheld block SHOWS the
/// placeholder instead.
#[test]
fn test_widgets_reasoning_collapsed_line_shows_the_elapsed_measure() -> Result<()> {
    // -- Setup & Fixtures
    let settled = reasoning_entry(Some("a private deliberation"), false, Some(1_240));
    let withheld = reasoning_entry(None, true, Some(700));

    // -- Exec
    let (settled_rows, settled_count) = render_with(&settled, false)?;
    let (withheld_rows, _) = render_with(&withheld, false)?;

    // -- Check: a rail is one row when closed, and the text stays out of it.
    assert_eq!(settled_count, 1, "a closed rail is one line");
    let line = row_text(&settled_rows, 0);
    assert!(line.contains("Thinking"), "line: {line:?}");
    assert!(line.contains("⏱"), "line: {line:?}");
    assert!(line.contains("1.2s"), "line: {line:?}");
    assert!(
        !line.contains("private"),
        "a closed rail never draws its text: {line:?}"
    );
    let withheld_line = row_text(&withheld_rows, 0);
    assert!(
        withheld_line.contains("thinking withheld"),
        "line: {withheld_line:?}"
    );
    Ok(())
}

/// WHEN the surface opens a rail, THE entry GROWS to carry the full text under
/// the one-liner, and closing it puts the one-line shape back.
#[test]
fn test_widgets_reasoning_expansion_draws_the_text_in_place() -> Result<()> {
    // -- Setup & Fixtures
    let entry = reasoning_entry(Some("first thought\nsecond thought"), false, Some(2_000));

    // -- Exec
    let (_closed, closed_rows) = render_with(&entry, false)?;
    let (open, open_rows) = render_with(&entry, true)?;

    // -- Check: the expansion adds the text rows below the one-liner.
    assert_eq!(closed_rows, 1, "a closed rail is one line");
    assert_eq!(open_rows, 3, "two text lines open under the one-liner");
    assert!(
        row_text(&open, 0).contains("2.0s"),
        "row 0 stays the one-liner: {:?}",
        row_text(&open, 0)
    );
    assert!(
        row_text(&open, 1).contains("first thought"),
        "row 1 carries the first line: {:?}",
        row_text(&open, 1)
    );
    assert!(
        row_text(&open, 2).contains("second thought"),
        "row 2 carries the second line: {:?}",
        row_text(&open, 2)
    );
    Ok(())
}

/// A withheld block has no text to expand: opening it changes nothing.
#[test]
fn test_widgets_reasoning_withheld_block_has_nothing_to_open() -> Result<()> {
    // -- Setup & Fixtures
    let entry = reasoning_entry(None, true, None);

    // -- Exec
    let (open, rows) = render_with(&entry, true)?;

    // -- Check
    assert_eq!(rows, 1, "a withheld rail stays one line");
    assert!(row_text(&open, 0).contains("thinking withheld"));
    Ok(())
}

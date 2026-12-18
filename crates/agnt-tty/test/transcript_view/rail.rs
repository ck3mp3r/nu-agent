//! The rail's expansion through the live tail: what a tail draws when the surface
//! has one of its rails open, and what it draws when it has none.
//!
//! The expansion is the row context the frame is planned under; the rows are the
//! entry's own — the one-liner, then the reasoning text under it — so these pin the
//! shape and the count together.

use agnt_render::Theme;
use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::{FamilyRender, RowContext};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{FramePlan, LayoutPlanner};

use crate::transcript_view::{DEFAULT_WIDTH, TailEntry, live_rows};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One settled rail entry, carrying `thinking` and its elapsed measure.
fn rail(thinking: Option<&str>) -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: thinking.map(str::to_string),
        redacted: false,
        elapsed_millis: Some(1_200),
    })
}

/// The tail one rail entry makes, at the fold index zero, planned `expanded`.
fn tail(entry: &TranscriptEntry, expanded: bool) -> Vec<TailEntry> {
    let mut manager = TranscriptManager::default();
    manager.append(entry.clone());
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(DEFAULT_WIDTH, expanded, 0));
    blocks(&plan, entry)
}

/// The plan's blocks as the live tail carries them: an entry's own block names the
/// entry, and a boundary block carries the rules' rows alone.
fn blocks(plan: &FramePlan, entry: &TranscriptEntry) -> Vec<TailEntry> {
    plan.items
        .iter()
        .map(|item| TailEntry {
            index: item.index,
            entry: item.entry.map(|_| entry.clone()),
            rows: item.rows.clone(),
        })
        .collect()
}

/// The rows `tail` draws, plain: no terminal, no colour.
fn rows(tail: &[TailEntry]) -> Vec<String> {
    live_rows(tail, DEFAULT_WIDTH, false, &Theme::default())
}

// endregion:    --- Fixtures

// region:    --- Draw

/// WHEN the surface has no rail open, THEN the rail draws its one-liner alone and
/// the reasoning text never reaches a row.
#[test]
fn test_transcript_view_rail_draws_the_one_liner_when_closed() -> Result<()> {
    // -- Setup & Fixtures
    let entry = rail(Some("weighing the seams"));
    let tail = tail(&entry, false);

    // -- Exec
    let closed = rows(&tail);

    // -- Check
    assert_eq!(
        closed.len(),
        1,
        "the one-liner is the whole entry: {closed:?}"
    );
    assert!(
        closed[0].contains("Thinking") && closed[0].contains("1.2s"),
        "the line carries the name and the measure: {closed:?}"
    );
    assert!(
        !closed[0].contains("weighing the seams"),
        "a closed rail draws no reasoning: {closed:?}"
    );
    Ok(())
}

/// WHEN the surface has the rail open, THEN the reasoning text opens under the
/// one-liner, on the rail's own gutter.
#[test]
fn test_transcript_view_rail_draws_its_text_when_open() -> Result<()> {
    // -- Setup & Fixtures
    let entry = rail(Some("weighing the seams\nthe seams settled"));
    let tail = tail(&entry, true);

    // -- Exec
    let opened = rows(&tail);

    // -- Check
    assert_eq!(
        opened.len(),
        3,
        "the one-liner and one row per line: {opened:?}"
    );
    assert!(
        opened[0].contains("Thinking"),
        "the one-liner stays the first row: {opened:?}"
    );
    assert_eq!(opened[1], "    weighing the seams");
    assert_eq!(opened[2], "    the seams settled");
    Ok(())
}

/// WHEN the rail is open, THEN the rows it draws are the rows it plans: the text
/// under it is no second derivation.
#[test]
fn test_transcript_view_rail_draws_the_rows_it_plans() -> Result<()> {
    // -- Setup & Fixtures
    let entry = rail(Some("a line of reasoning that wraps\nat the panel's width"));
    let tail = tail(&entry, true);
    let planned = entry.rows(&RowContext::new(DEFAULT_WIDTH, true, 0)).len();

    // -- Exec
    let drawn = rows(&tail);

    // -- Check
    assert_eq!(
        drawn.len(),
        planned,
        "the painted rows are the planned rows: {drawn:?}"
    );
    Ok(())
}

/// WHEN a rail carries no text, THEN opening it draws nothing under the one-liner:
/// a withheld block has no rows to open.
#[test]
fn test_transcript_view_rail_with_no_text_opens_no_row() -> Result<()> {
    // -- Setup & Fixtures
    let entry = rail(None);
    let tail = tail(&entry, true);

    // -- Exec
    let opened = rows(&tail);

    // -- Check
    assert_eq!(
        opened.len(),
        1,
        "the one-liner is the whole entry: {opened:?}"
    );
    assert!(
        opened[0].contains("Thinking"),
        "the line is the rail's: {opened:?}"
    );
    Ok(())
}

// endregion:    --- Draw

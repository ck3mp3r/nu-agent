//! The store's O(1) per-row head-columns accessor: it answers each measured plan
//! row's recorded head columns from the plan item and one memo slot, with no entry
//! projection.

use super::*;

use crate::state::TranscriptStore;

// ---------------------------------------------------------------------------
// The head-columns accessor
// ---------------------------------------------------------------------------

/// WHEN the store measured its entries, THE `row_head_columns` accessor SHALL
/// answer the painted row's first content column for every plan row, and `0` for
/// a spacer row.
#[test]
fn test_row_head_columns_matches_the_recorded_heads() -> Result<()> {
    // -- Setup & Fixtures: a user turn, an assistant reply, and a bare tool call.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "user turn");
    push_assistant(&mut state, "assistant reply");
    state.transcript.push_entry(simple_tool_entry());

    // -- Exec & Check: a store that has not measured answers no row.
    assert_eq!(
        state.transcript.row_head_columns(0),
        None,
        "a store with no memo names no row"
    );

    // -- Exec
    state.transcript.rebuild_memo(width);

    // -- Check: every plan row answers the column its content opens on.
    assert_heads_match_row_cells(&state, "wholesale rebuild")?;

    // -- Exec & Check: a spacer row paints no head, so it answers zero.
    let spacer = state
        .transcript
        .frame_plan()
        .items
        .iter()
        .find(|item| item.entry.is_none())
        .ok_or("the fixture should plan at least one spacer row")?;
    assert_eq!(
        state.transcript.row_head_columns(spacer.rect.row),
        Some(0),
        "a spacer row reserves no head columns"
    );

    // -- Exec: a width change re-measures every entry.
    state.transcript.rebuild_memo(40);

    // -- Check: the answers track the narrower plan.
    assert_heads_match_row_cells(&state, "after a width change")?;
    Ok(())
}

/// WHEN a row lies outside the plan, or the store has no memo at a width, THEN
/// `row_head_columns` SHALL answer `None`.
#[test]
fn test_row_head_columns_answers_none_outside_the_plan() -> Result<()> {
    // -- Setup & Fixtures: a measured store over one user turn.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "user turn");
    state.transcript.rebuild_memo(width);
    let total = state.transcript.total_visual_rows();

    // -- Exec & Check: a row at or past the plan's last row names no block.
    assert_eq!(state.transcript.row_head_columns(total), None);
    assert_eq!(state.transcript.row_head_columns(total + 5), None);

    // -- Check: a row inside the plan answers its head columns.
    assert!(
        state.transcript.row_head_columns(total - 1).is_some(),
        "the plan's last row carries a recorded head"
    );

    // -- Exec & Check: a store that never measured answers no row at all.
    let unmeasured = TranscriptStore::default();
    assert_eq!(unmeasured.row_head_columns(0), None);
    Ok(())
}

/// WHEN `row_head_columns` answers every plan row, THE read SHALL project no
/// entry: the store's re-measure cost stays where it was.
#[test]
fn test_row_head_columns_reads_without_projecting() -> Result<()> {
    // -- Setup & Fixtures: a measured store over three entries.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "user turn");
    push_assistant(&mut state, "assistant reply");
    state.transcript.push_entry(simple_tool_entry());
    state.transcript.rebuild_memo(width);
    let total = state.transcript.total_visual_rows();
    let (_, calls_before) = state.transcript.remeasure_cost();

    // -- Exec: read every plan row's head columns.
    for row in 0..total {
        state
            .transcript
            .row_head_columns(row)
            .ok_or_else(|| format!("row {row} should answer its head columns"))?;
    }

    // -- Check: the read measured and projected nothing.
    assert_eq!(
        state.transcript.remeasure_cost().1,
        calls_before,
        "the accessor must not re-measure or project an entry"
    );
    Ok(())
}

// -- Test Support

/// Assert `row_head_columns` answers the first content column `row_cells` paints
/// for every plan row, and that at least one row reserves head columns.
fn assert_heads_match_row_cells(state: &AppState, context: &str) -> Result<()> {
    let total = state.transcript.total_visual_rows();
    let mut nonzero = false;
    for row in 0..total {
        let cells = state
            .transcript
            .row_cells(row)
            .ok_or_else(|| format!("row {row} should have cells {context}"))?;
        let head = state
            .transcript
            .row_head_columns(row)
            .ok_or_else(|| format!("row {row} should have head columns {context}"))?;
        assert_eq!(
            head,
            cells.row_range().0,
            "head columns of plan row {row} must match the painted row {context}"
        );
        nonzero |= head > 0;
    }
    assert!(
        nonzero,
        "the fixture should reserve head columns on some row {context}"
    );
    Ok(())
}

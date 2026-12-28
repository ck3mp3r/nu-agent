//! The memo's per-row gutter record: the head columns each measured row reserves
//! ahead of its content, recorded in the same walk as the row counts.

use super::*;

use agnt_render::transcript::entry::{BannerEntry, NoticeEntry, ReasoningEntry};
use agnt_render::transcript::ir::NoticeKind;

// ---------------------------------------------------------------------------
// Head columns — the memo's per-row gutter record
// ---------------------------------------------------------------------------

/// WHEN the memo measures an entry, THE memo SHALL record each plan row's head
/// columns equal to the painted row's first content column — user, tool,
/// assistant, notice, and centered-banner rows alike. A spacer row SHALL answer
/// zero, and a store with no memo SHALL hold no slot.
#[test]
fn test_measure_memo_records_head_columns_matching_row_cells() -> Result<()> {
    // -- Setup & Fixtures: one entry per family the frame paints.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "user turn");
    push_assistant(&mut state, "assistant reply");
    state.transcript.push_entry(simple_tool_entry());
    state.transcript.push_entry(diff_tool_entry());
    state
        .transcript
        .push_entry(TranscriptEntry::Notice(NoticeEntry {
            kind: NoticeKind::System,
            text: "a system notice".to_string(),
        }));
    state
        .transcript
        .push_entry(TranscriptEntry::Banner(BannerEntry {
            text: "banner".to_string(),
        }));

    // -- Exec & Check: a store with no memo records no head slot.
    assert!(
        state.transcript.memo.head_columns.is_empty(),
        "a store with no memo records no head columns"
    );

    // -- Exec
    state.transcript.rebuild_memo(width);

    // -- Check: every plan row's recorded head equals the painted row's first
    // content column.
    assert_head_columns_match(&state, "wholesale rebuild")?;

    // -- Exec & Check: a blank spacer row answers zero.
    let spacer = state
        .transcript
        .frame_plan()
        .items
        .iter()
        .find(|item| item.entry.is_none())
        .ok_or("the fixture should plan at least one spacer row")?;
    assert_eq!(
        recorded_head_columns(&state, spacer.rect.row),
        Some(0),
        "a blank spacer row answers zero head columns"
    );

    // -- Exec & Check: a row inside an entry that paints no head records zero —
    // the diff card's surface rows carry `RowHead::none()`.
    let blank_head = state
        .transcript
        .frame_plan()
        .items
        .iter()
        .filter(|item| item.entry.is_some())
        .flat_map(|item| item.rect.row..item.rect.end())
        .find(|&row| recorded_head_columns(&state, row) == Some(0))
        .ok_or("the diff card's surface row should paint no head")?;
    let cells = state
        .transcript
        .row_cells(blank_head)
        .ok_or("the blank-head row should have cells")?;
    assert_eq!(
        cells.row_range().0,
        0,
        "a row that paints no head has its content at column zero"
    );

    // -- Exec: a width change re-measures every entry.
    let narrow = 40;
    state.transcript.rebuild_memo(narrow);

    // -- Check: the recorded columns track the narrower plan.
    assert_head_columns_match(&state, "after a width change")?;
    Ok(())
}

/// WHEN the store re-measures one entry in place, toggles a reasoning rail, or
/// defers a pushed entry, THE memo SHALL track the plan with one measure per
/// entry and no projection in the read.
#[test]
fn test_memo_head_columns_remeasure_in_the_same_walk() -> Result<()> {
    // -- Setup & Fixtures: a user turn, an assistant reply, and a closed rail.
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "first user turn");
    push_assistant(&mut state, "assistant reply");
    state
        .transcript
        .push_entry(TranscriptEntry::Reasoning(ReasoningEntry {
            status: ItemStatus::Done,
            thinking: Some("line one\nline two".to_string()),
            redacted: false,
            elapsed_millis: Some(1200),
        }));
    state.transcript.rebuild_memo(width);
    let (_, calls_before) = state.transcript.remeasure_cost();

    // -- Exec: remeasure entry 0 in place with a longer body.
    let entry = state
        .transcript
        .entry_mut(0)
        .ok_or("entry 0 should exist")?;
    *entry = TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: "a longer first user turn\nwith a second line".to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });
    state.transcript.ensure_memo(width);

    // -- Check: one re-measure, and the recorded columns follow the new plan.
    let (_, calls) = state.transcript.remeasure_cost();
    assert_eq!(
        calls.saturating_sub(calls_before),
        1,
        "the frame measures the mutated entry once"
    );
    assert_head_columns_match(&state, "after an in-place re-measure")?;

    // -- Exec: read every plan row's head columns.
    let (_, calls_before_read) = state.transcript.remeasure_cost();
    for row in 0..state.transcript.total_visual_rows() {
        recorded_head_columns(&state, row)
            .ok_or_else(|| format!("row {row} should have a recorded head"))?;
    }

    // -- Check: the read projects no entry.
    assert_eq!(
        state.transcript.remeasure_cost().1,
        calls_before_read,
        "the memo read must not re-measure or project an entry"
    );

    // -- Exec: open the reasoning rail in place.
    assert!(
        state.transcript.toggle_reasoning_at(2),
        "the rail should toggle"
    );

    // -- Check: the rail re-measures once and its rows carry the rail head.
    let (_, calls) = state.transcript.remeasure_cost();
    assert_eq!(
        calls.saturating_sub(calls_before),
        2,
        "the rail toggle measures the rail once"
    );
    assert_head_columns_match(&state, "after a reasoning-rail toggle")?;

    // -- Exec: push another entry; the store defers its measure to the frame.
    let (_, calls_before_push) = state.transcript.remeasure_cost();
    push_assistant(&mut state, "a later reply");
    assert_eq!(
        state.transcript.remeasure_cost().1,
        calls_before_push,
        "a push defers its measure to the frame"
    );

    // -- Check: the deferred entry holds an empty head slot and the plan covers
    // none of its rows.
    let deferred = state
        .transcript
        .entries()
        .len()
        .checked_sub(1)
        .ok_or("the push should add an entry")?;
    assert!(
        state
            .transcript
            .memo
            .head_columns
            .get(deferred)
            .is_some_and(Vec::is_empty),
        "a deferred entry holds an empty head slot"
    );
    let block = state
        .transcript
        .frame_plan()
        .entry(deferred)
        .ok_or("the deferred entry should have a planned block")?;
    assert_eq!(
        block.rect.end(),
        block.rect.row,
        "the plan covers none of the deferred entry's rows"
    );
    state.transcript.ensure_memo(width);

    // -- Check: exactly one measure at the frame, and the memo tracks the
    // pushed entry's rows.
    let (_, calls) = state.transcript.remeasure_cost();
    assert_eq!(
        calls.saturating_sub(calls_before_push),
        1,
        "the frame measures the pushed entry once"
    );
    assert_head_columns_match(&state, "after a deferred push")?;
    Ok(())
}

/// WHEN a transcript-cap eviction or the truncate path runs, THE memo's recorded
/// head columns SHALL drain/truncate in lockstep with the row counts,
/// `memo_valid` SHALL stay true, and THE recorded values SHALL follow the
/// surviving plan.
#[test]
fn test_memo_head_columns_stay_in_lockstep_with_eviction_and_truncate() -> Result<()> {
    // -- Setup & Fixtures: a measured store filled to the cap.
    let width = 60;
    let mut state = AppState::default();
    for index in 0..MAX_TRANSCRIPT_ENTRIES {
        push_assistant(&mut state, &format!("line {index}"));
    }
    state.transcript.rebuild_memo(width);

    // -- Exec: one more push evicts the oldest entry and defers its own measure.
    push_assistant(&mut state, "last line");
    state.transcript.ensure_memo(width);

    // -- Check: the memo is valid at the cap and the surviving rows' heads
    // follow the plan.
    assert_eq!(state.transcript.entries().len(), MAX_TRANSCRIPT_ENTRIES);
    assert!(
        state.transcript.memo_valid(width),
        "the memo must stay valid after a cap eviction"
    );
    assert_head_columns_match(&state, "after cap eviction")?;

    // -- Exec: truncate the tail away.
    state.transcript.truncate(2);

    // -- Check: the memo is valid at the truncated length and the surviving
    // rows' heads follow the truncated plan.
    assert!(
        state.transcript.memo_valid(width),
        "the memo must stay valid after a truncate"
    );
    assert_head_columns_match(&state, "after a truncate")?;
    Ok(())
}

// -- Test Support

/// The memo's recorded head columns for plan row `row`, indexed through the frame
/// plan: `None` for a row the plan does not cover or a store with no memo,
/// `Some(0)` for a spacer row, and the entry's memo slot otherwise.
fn recorded_head_columns(state: &AppState, row: usize) -> Option<usize> {
    state.transcript.memo_width?;
    let item = state
        .transcript
        .frame_plan()
        .items
        .iter()
        .find(|item| row >= item.rect.row && row < item.rect.end())?;
    if item.entry.is_none() {
        return Some(0);
    }
    let offset = row - item.rect.row;
    state
        .transcript
        .memo
        .head_columns
        .get(item.index)?
        .get(offset)
        .copied()
}

/// Assert the memo's recorded head columns equal `RowCells::from_row`'s gutter
/// columns for every plan row at the measured width — the row's first content
/// column, read from the same write path the pane paints with.
fn assert_head_columns_match(state: &AppState, context: &str) -> Result<()> {
    let total = state.transcript.total_visual_rows();
    let mut nonzero = false;
    for row in 0..total {
        let cells = state
            .transcript
            .row_cells(row)
            .ok_or_else(|| format!("row {row} should have cells {context}"))?;
        let recorded = recorded_head_columns(state, row)
            .ok_or_else(|| format!("row {row} should have a recorded head {context}"))?;
        assert_eq!(
            recorded,
            cells.row_range().0,
            "head columns of plan row {row} must match the painted row {context}"
        );
        nonzero |= recorded > 0;
    }
    assert!(
        nonzero,
        "the fixture should record at least one nonzero head {context}"
    );
    assert!(
        state
            .transcript
            .memo
            .head_columns
            .get(state.transcript.entries().len())
            .is_none(),
        "the memo has no slot past the last entry {context}"
    );
    Ok(())
}

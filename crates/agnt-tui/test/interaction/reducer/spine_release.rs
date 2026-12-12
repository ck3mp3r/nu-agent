//! The turn-end release belongs to the strict spine.
//!
//! The stream ring is lossy, so its `TurnRecord::Completed` is display-only: a
//! lagged subscription that drops the record must not strand `input_locked`,
//! and a stale record that folds after the next turn started must not touch
//! the turn that now owns the surface.

use super::*;

use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::{InferenceId, InferenceRecord, NoticeKind};

// region:    --- Test Support

/// One streamed reasoning delta of the named call, on the record lane.
fn reasoning_chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningChunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

/// One settled reasoning block of the named call.
fn reasoning_settled(inference: InferenceId, thinking: &str, elapsed_millis: u64) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference,
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(elapsed_millis),
    })
}

/// Every reasoning rail the transcript holds, in order.
fn rails(state: &AppState) -> Vec<&ReasoningEntry> {
    state
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Reasoning(reasoning) => Some(reasoning),
            _ => None,
        })
        .collect()
}

// endregion: --- Test Support

#[test]
fn test_spine_turn_completed_releases_locked_input() -> Result<()> {
    // -- Setup & Fixtures: a running turn the surface locked.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    assert!(state.input_locked, "the turn start locks the input");
    assert_eq!(state.phase, UiPhase::Busy);

    // -- Exec: the spine step folds; no ring record is delivered at all.
    let changed = fold_turn_completed(&mut state);

    // -- Check: the spine step alone releases the turn.
    assert!(changed, "the spine step changes the surface");
    assert!(
        !state.input_locked,
        "a lagged ring must not strand the input lock"
    );
    assert_eq!(state.phase, UiPhase::Idle);
    assert!(!state.is_active_cycle());
    assert_eq!(active_prompt_id(&state), None);
    assert_reducer_invariants(&state);

    // -- Exec & Check: the release sequence running twice for one turn leaves
    // the settled state alone.
    let settled = (
        state.phase,
        state.input_locked,
        state.is_active_cycle(),
        state.transcript.len(),
    );
    fold_turn_completed(&mut state);
    assert_eq!(
        (
            state.phase,
            state.input_locked,
            state.is_active_cycle(),
            state.transcript.len(),
        ),
        settled,
        "a repeated release stays consistent"
    );
    assert_eq!(active_prompt_id(&state), None);
    Ok(())
}

#[test]
fn test_stale_ring_completed_after_spine_release_is_noop() -> Result<()> {
    // -- Setup & Fixtures: a running turn with a prompt stacked behind it.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    state.enqueue_prompt("next".to_string());

    // -- Exec: the spine releases the turn and the loop drains the queue into
    // the next turn, which a prompt typed while busy then follows.
    fold_turn_completed(&mut state);
    let dispatched = state.take_next_prompt_for_execution();
    state.enqueue_prompt("later".to_string());

    let next_active = active_prompt_id(&state);
    let pending_before = pending_prompt_ids(&state);
    let transcript_before = state.transcript.entries().to_vec();
    let phase_before = state.phase;
    let locked_before = state.input_locked;

    // -- Check: the next turn owns the surface before the stale record folds.
    assert_eq!(dispatched.as_deref(), Some("next"));
    assert!(
        next_active.is_some(),
        "the drained prompt is the active turn"
    );
    assert_eq!(phase_before, UiPhase::Busy);

    // -- Exec: the ring's stale completion folds last.
    let changed = reduce_ui(&mut state, turn_completed(0));

    // -- Check: the stale record moves nothing.
    assert!(!changed, "a stale ring completion changes nothing");
    assert_eq!(state.input_locked, locked_before, "no lock state changes");
    assert_eq!(state.phase, phase_before, "no phase changes");
    assert_eq!(
        active_prompt_id(&state),
        next_active,
        "the next turn stays active"
    );
    assert_eq!(
        pending_prompt_ids(&state),
        pending_before,
        "no queue drains"
    );
    assert_eq!(state.transcript.entries(), transcript_before);
    Ok(())
}

/// A failed turn's release rides the spine, never the narration lane.
///
/// The `TurnError` notice is narration, and narration is the lossy lane: a
/// dropped notice must not strand the input lock. The failed turn's spine step
/// is the release, and it is the only one that has to arrive.
#[test]
fn test_failed_turn_spine_step_releases_with_narration_silent() -> Result<()> {
    // -- Setup & Fixtures: a running turn the surface locked.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    assert!(state.input_locked, "the turn start locks the input");
    assert_eq!(state.phase, UiPhase::Busy);

    // -- Exec: the failed turn's spine step folds; the `TurnError` notice never
    // arrives.
    let changed = fold_turn_completed(&mut state);

    // -- Check: the spine step alone releases the turn, so the composer accepts
    // a new prompt again.
    assert!(changed, "the spine step changes the surface");
    assert!(
        !state.input_locked,
        "a dropped error notice must not strand the input lock"
    );
    assert_eq!(state.phase, UiPhase::Idle);
    assert!(!state.is_active_cycle());
    assert_eq!(active_prompt_id(&state), None);
    assert_reducer_invariants(&state);

    // -- Exec: the notice arrives late, after the release.
    let before = state.transcript.len();
    reduce_narration(
        &mut state,
        system_message(NoticeKind::TurnError, "provider exploded"),
    );

    // -- Check: the error keeps its transcript row and moves no lock state.
    assert_eq!(
        state.transcript.len(),
        before + 1,
        "the late notice still renders its row"
    );
    assert!(
        !state.input_locked,
        "a late error notice must not re-lock the input"
    );
    assert_eq!(state.phase, UiPhase::Idle);
    assert_reducer_invariants(&state);
    Ok(())
}

/// A failed turn's release stops the rail it left streaming.
///
/// The error path publishes no stop record, so the release is the only close: a
/// still-streaming rail becomes `Cancelled`, and its boundary is consumed so the
/// next call opens a fresh rail instead of re-keying the stale one.
#[test]
fn test_failed_turn_release_cancels_the_open_rail() -> Result<()> {
    // -- Setup & Fixtures: a turn whose call streamed thinking and then failed.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    let call = InferenceId::mint();
    reduce_ui(&mut state, reasoning_chunk(call, "still thinking"));
    assert_eq!(rails(&state).len(), 1, "the chunk opens the rail");
    assert_eq!(rails(&state)[0].status, ItemStatus::InProgress);
    assert!(state.transcript.reasoning_stream_start.is_some());

    // -- Exec: the failed turn's spine step releases the turn.
    let changed = fold_turn_completed(&mut state);

    // -- Check: the rail morphs in place and its boundary closes.
    assert!(changed);
    assert_eq!(rails(&state).len(), 1, "the release morphs, never pushes");
    assert_eq!(
        rails(&state)[0].status,
        ItemStatus::Cancelled,
        "the spinner must not outlive the failed turn"
    );
    assert!(
        state.transcript.reasoning_stream_start.is_none(),
        "the boundary is consumed, so no later fold morphs this rail"
    );
    assert_reducer_invariants(&state);

    // -- Exec: the next turn's call streams its own thinking.
    let before = state.transcript.len();
    let next = InferenceId::mint();
    let changed = reduce_ui(&mut state, reasoning_chunk(next, "a fresh thought"));

    // -- Check: a fresh rail opens; the cancelled one is untouched.
    assert!(changed, "the new call opens a fresh rail");
    assert_eq!(state.transcript.len(), before + 1, "a new rail is pushed");
    let rails = rails(&state);
    assert_eq!(rails.len(), 2);
    assert_eq!(rails[0].status, ItemStatus::Cancelled);
    assert_eq!(rails[1].status, ItemStatus::InProgress);
    Ok(())
}

/// A settled rail is never relabelled by the release: `Cancelled` describes a
/// turn interrupted mid-thought, never content that already settled.
#[test]
fn test_failed_turn_release_leaves_a_settled_rail_done() -> Result<()> {
    // -- Setup & Fixtures: the call settled its rail before the turn failed.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    let call = InferenceId::mint();
    reduce_ui(&mut state, reasoning_chunk(call, "a settled thought"));
    reduce_ui(
        &mut state,
        reasoning_settled(call, "a settled thought", 1_200),
    );
    assert_eq!(rails(&state)[0].status, ItemStatus::Done);

    // -- Exec
    fold_turn_completed(&mut state);

    // -- Check
    let rails = rails(&state);
    assert_eq!(rails.len(), 1);
    assert_eq!(
        rails[0].status,
        ItemStatus::Done,
        "settled content keeps its status"
    );
    assert_eq!(rails[0].summary(), "1.2s", "the one-liner survives");
    Ok(())
}

/// A turn with no rail open releases without touching the transcript.
#[test]
fn test_failed_turn_release_without_a_rail_is_a_noop() -> Result<()> {
    // -- Setup & Fixtures: a running turn that streamed no reasoning.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    let before = state.transcript.entries().to_vec();
    assert!(state.transcript.reasoning_stream_start.is_none());

    // -- Exec
    fold_turn_completed(&mut state);

    // -- Check: no entry moved and no boundary appeared.
    assert_eq!(state.transcript.entries(), before.as_slice());
    assert!(state.transcript.reasoning_stream_start.is_none());
    assert!(rails(&state).is_empty());
    Ok(())
}

/// A turn that completes normally after its rail settled releases without
/// changing the rail: the boundary outliving the settle is intentional, so the
/// release finds a `Done` rail and leaves it alone.
#[test]
fn test_completed_turn_release_leaves_the_settled_rail_alone() -> Result<()> {
    // -- Setup & Fixtures: the rail settles and the call completes.
    let mut state = busy_state_with_clean_transcript();
    reduce_ui(&mut state, inference_started());
    let call = InferenceId::mint();
    reduce_ui(&mut state, reasoning_chunk(call, "a thought"));
    reduce_ui(&mut state, reasoning_settled(call, "a thought", 2_400));
    reduce_ui(
        &mut state,
        inference_completed(10, 20, Some(30), None, false),
    );
    let settled = rails(&state)[0].clone();
    assert_eq!(settled.status, ItemStatus::Done);

    // -- Exec
    fold_turn_completed(&mut state);

    // -- Check
    let rails = rails(&state);
    assert_eq!(rails.len(), 1);
    assert_eq!(rails[0].status, settled.status);
    assert_eq!(rails[0].summary(), settled.summary());
    assert_eq!(rails[0].thinking, settled.thinking);
    Ok(())
}

/// The replay boundary runs the same release, and a replayed rail is always
/// settled: the restore never relabels history as cancelled.
#[test]
fn test_replayed_turn_boundary_leaves_replayed_rails_done() -> Result<()> {
    // -- Setup & Fixtures: the log the drawer replays.
    let mut state = AppState::default();
    let call = InferenceId::mint();

    // -- Exec
    crate::state::replay_records(
        &mut state,
        [
            reasoning_chunk(call, "a replayed thought"),
            reasoning_settled(call, "a replayed thought", 0),
            turn_completed(0),
        ],
    );

    // -- Check
    let rails = rails(&state);
    assert_eq!(rails.len(), 1, "the replay restores one rail");
    assert_eq!(
        rails[0].status,
        ItemStatus::Done,
        "the release never relabels a replayed rail"
    );
    assert!(
        state.transcript.reasoning_stream_start.is_none(),
        "a replayed boundary leaves no live cursor"
    );
    Ok(())
}

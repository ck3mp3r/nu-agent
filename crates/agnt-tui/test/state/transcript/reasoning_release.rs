//! The lane close a turn's release runs: which rails it morphs and which it
//! leaves alone.
//!
//! The release owns the turn's leftovers, so its close is the rule a failed turn
//! relies on: an `InProgress` rail is morphed and its boundary consumed, and
//! every other shape is a no-op.

use super::*;

use agnt_runtime::protocol::events::{InferenceId, InferenceRecord, SessionRecord};

/// Fold one reasoning delta: the rail opens where it streams.
fn stream_rail(state: &mut AppState, call: InferenceId) {
    state.fold_record(&SessionRecord::Inference(InferenceRecord::ReasoningChunk {
        inference: call,
        delta: "a thought".to_string(),
        aggregated: "a thought".to_string(),
    }));
}

/// Fold one settled rail.
fn settle_rail(state: &mut AppState, call: InferenceId) {
    state.fold_record(&SessionRecord::Inference(
        InferenceRecord::ReasoningSettled {
            inference: call,
            thinking: Some("a thought".to_string()),
            redacted: false,
            elapsed_millis: Some(1_000),
        },
    ));
}

#[test]
fn test_state_transcript_close_open_reasoning_rail_without_a_rail_is_a_noop() -> Result<()> {
    // -- Setup & Fixtures: a store that streamed no reasoning at all.
    let mut state = AppState::default();

    // -- Exec
    let changed = state.record_fold.close_lanes(&mut state.transcript);

    // -- Check
    assert!(!changed, "no rail means nothing to close");
    assert!(state.transcript.entries().is_empty(), "nothing is pushed");
    assert!(state.transcript.reasoning_stream_start.is_none());

    // -- Setup & Fixtures: rows, but still no rail.
    push_assistant(&mut state, "an answer");

    // -- Exec
    let changed = state.record_fold.close_lanes(&mut state.transcript);

    // -- Check
    assert!(!changed, "a row that is not a rail is not closed");
    assert_eq!(state.transcript.len(), 1, "no entry is pushed or dropped");
    Ok(())
}

#[test]
fn test_state_transcript_close_open_reasoning_rail_leaves_a_settled_rail() -> Result<()> {
    // -- Setup & Fixtures: a rail that settled, whose boundary outlived it.
    let mut state = AppState::default();
    let call = InferenceId::mint();
    stream_rail(&mut state, call);
    settle_rail(&mut state, call);
    assert!(state.transcript.reasoning_stream_start.is_some());
    let settled = state.transcript.entries().to_vec();

    // -- Exec: the turn's release closes the rail.
    let changed = state.record_fold.close_lanes(&mut state.transcript);

    // -- Check: the settled rail keeps its status, and the boundary is consumed.
    assert!(!changed, "a settled rail reports no change");
    assert_eq!(
        state.transcript.entries(),
        settled.as_slice(),
        "settled content is never relabelled"
    );
    assert!(
        state.transcript.reasoning_stream_start.is_none(),
        "the release consumes the boundary"
    );
    Ok(())
}

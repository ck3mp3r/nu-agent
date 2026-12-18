//! The store's collapse of the most recent expanded rail: one rail per call,
//! reported as a change, and never a settle.

use super::*;

use agnt_runtime::protocol::events::{InferenceId, InferenceRecord, SessionRecord};

/// Push one settled rail and return its index.
fn push_rail(state: &mut AppState, thinking: &str) -> Result<usize> {
    let call = InferenceId::mint();
    state.fold_record(&SessionRecord::Inference(
        InferenceRecord::ReasoningSettled {
            inference: call,
            thinking: Some(thinking.to_string()),
            redacted: false,
            elapsed_millis: Some(1_000),
        },
    ));
    state
        .transcript
        .len()
        .checked_sub(1)
        .ok_or_else(|| "the rail must be pushed".into())
}

#[test]
fn test_state_transcript_collapse_latest_reasoning_is_a_noop_without_expanded_rails() -> Result<()>
{
    // -- Setup & Fixtures: an empty store.
    let mut state = AppState::default();

    // -- Exec
    let changed = state.transcript.collapse_latest_reasoning();

    // -- Check
    assert!(!changed, "no rail means nothing to collapse");
    assert!(state.transcript.entries().is_empty());

    // -- Setup & Fixtures: a rail the user never opened.
    let rail = push_rail(&mut state, "a thought")?;
    assert!(!state.transcript.is_reasoning_expanded(rail));
    let before = state.transcript.entries().to_vec();

    // -- Exec
    let changed = state.transcript.collapse_latest_reasoning();

    // -- Check: a collapsed rail is left as it was.
    assert!(!changed, "only an expanded rail changes");
    assert_eq!(state.transcript.entries(), before.as_slice());
    assert!(!state.transcript.is_reasoning_expanded(rail));
    Ok(())
}

#[test]
fn test_state_transcript_collapse_latest_reasoning_folds_most_recent_first() -> Result<()> {
    // -- Setup & Fixtures: two rails, both expanded.
    let mut state = AppState::default();
    let first = push_rail(&mut state, "first thought")?;
    let second = push_rail(&mut state, "second thought")?;
    assert!(state.transcript.toggle_reasoning_at(first));
    assert!(state.transcript.toggle_reasoning_at(second));

    // -- Exec & Check: the first call folds the most recent rail only.
    assert!(state.transcript.collapse_latest_reasoning());
    assert!(
        !state.transcript.is_reasoning_expanded(second),
        "the most recent rail folds first"
    );
    assert!(
        state.transcript.is_reasoning_expanded(first),
        "collapsing one rail touches no other"
    );

    // -- Exec & Check: the next call folds the remaining rail.
    assert!(state.transcript.collapse_latest_reasoning());
    assert!(!state.transcript.is_reasoning_expanded(first));

    // -- Exec & Check: nothing expanded is reported as no change.
    assert!(!state.transcript.collapse_latest_reasoning());
    Ok(())
}

#[test]
fn test_state_transcript_collapse_latest_reasoning_remeasures_the_rail() -> Result<()> {
    // -- Setup & Fixtures: one rail with wrapping text, measured at 40 columns.
    let mut state = AppState::default();
    let rail = push_rail(&mut state, &vec!["thinking"; 60].join(" "))?;
    state.transcript.rebuild_memo(40);
    let collapsed_rows = state.transcript.total_visual_rows();
    assert!(state.transcript.toggle_reasoning_at(rail));
    let expanded_rows = state.transcript.total_visual_rows();
    assert!(
        expanded_rows > collapsed_rows,
        "the expansion draws the rail's text"
    );

    // -- Exec
    assert!(state.transcript.collapse_latest_reasoning());

    // -- Check: the collapsed rail measures back to its one-liner.
    assert_eq!(
        state.transcript.total_visual_rows(),
        collapsed_rows,
        "the collapse re-measures the rail it folded"
    );
    Ok(())
}

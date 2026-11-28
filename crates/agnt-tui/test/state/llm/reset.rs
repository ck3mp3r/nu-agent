use super::*;

// ---------------------------------------------------------------------------
// InferenceOutputReset — the retried call's provisional output is discarded
// ---------------------------------------------------------------------------

/// WHEN `NarrationEvent::InferenceOutputReset` folds, THE transcript SHALL drop
/// the streamed block the active call opened and close its stream cursor, and
/// THE fold SHALL report the change so the surface repaints.
#[test]
fn test_state_llm_reset_fold_discards_the_provisional_block() -> Result<()> {
    // -- Setup & Fixtures: a streamed block a retry replaces.
    let mut state = busy_state_with_clean_transcript();
    reduce_llm(&mut state, assistant_message("provisional text"));
    let start = state
        .transcript
        .assistant_stream_start
        .ok_or("the chunk must open the streamed block")?;
    assert!(
        state.transcript.len() > start,
        "the provisional block must be in the transcript"
    );

    // -- Exec
    let changed = reduce_llm(&mut state, NarrationEvent::InferenceOutputReset);

    // -- Check
    assert!(changed, "discarding a block must report the change");
    assert_eq!(state.transcript.len(), start, "the block is dropped");
    assert!(
        !state.transcript.entries().iter().any(is_assistant_entry),
        "no assistant row survives the reset"
    );
    assert!(
        state.transcript.assistant_stream_start.is_none(),
        "the stream cursor closes"
    );
    Ok(())
}

/// A reset with nothing streaming changes nothing and reports nothing: the
/// retry of a call that drew no provisional output is a no-op.
#[test]
fn test_state_llm_reset_fold_with_nothing_streamed_changes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = busy_state_with_clean_transcript();

    // -- Exec
    let changed = reduce_llm(&mut state, NarrationEvent::InferenceOutputReset);

    // -- Check
    assert!(!changed, "an empty reset must report no change");
    assert!(state.transcript.entries().is_empty());
    assert!(state.transcript.assistant_stream_start.is_none());
    Ok(())
}

/// The reset is a method on the llm state, and it is exactly the truncate plus
/// the cursor close: a call outside the fold gets the same result.
#[test]
fn test_state_llm_discard_streamed_drops_the_block_and_closes_the_cursor() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = busy_state_with_clean_transcript();
    reduce_llm(&mut state, assistant_message("provisional text"));
    let start = state
        .transcript
        .assistant_stream_start
        .ok_or("the chunk must open the streamed block")?;

    // -- Exec
    let discarded = state.llm.discard_streamed(&mut state.transcript);

    // -- Check
    assert!(discarded, "the open block is discarded");
    assert_eq!(state.transcript.len(), start);
    assert!(state.transcript.assistant_stream_start.is_none());
    Ok(())
}

/// WHEN a stop record folds, THE routing SHALL read the `StopCause` alone: a
/// whitespace-only reason with a non-cancel cause appends the reason as before
/// instead of discarding the streamed block.
#[test]
fn test_state_llm_stopped_routes_by_cause_not_by_reason() -> Result<()> {
    // -- Setup & Fixtures: a streamed block and a stop whose reason is blank.
    let mut state = busy_state_with_clean_transcript();
    reduce_llm(&mut state, assistant_message("provisional text"));

    // -- Exec: `Other` is not a cancel, so this is the append path.
    let changed = reduce_llm(&mut state, inference_stopped("   ".to_string()));

    // -- Check: no discard happened and the cursor closed on the append path.
    assert!(
        changed,
        "a non-cancel stop must route by cause and append its reason"
    );
    assert!(
        state.transcript.entries().iter().any(is_assistant_entry),
        "the streamed block survives a blank-reason stop"
    );
    assert!(state.transcript.assistant_stream_start.is_none());
    Ok(())
}

use super::*;

/// An LLM start from idle moves the phase to Busy and locks input; a start
/// while already busy is a phase no-op that keeps the status line.
#[test]
fn llm_start_transitions_phase_and_locks_input() -> Result<()> {
    // -- Setup & Fixtures
    let mut idle = AppState::default();

    // -- Exec
    reduce_llm(&mut idle, inference_started());

    // -- Check
    assert_eq!(idle.phase, UiPhase::Busy);
    assert!(idle.input_locked);

    // -- Setup & Fixtures: already busy.
    let mut busy = busy_state_with_clean_transcript();
    busy.status.message.set_message("Tool: prior");

    // -- Exec
    reduce_llm(&mut busy, inference_started());

    // -- Check
    assert_eq!(busy.phase, UiPhase::Busy);
    assert_eq!(busy.status.message.status_line(), "Tool: prior");
    assert!(busy.input_locked);

    // -- Setup & Fixtures: token usage recording.
    let mut state = AppState::default();

    // -- Exec
    reduce_llm(
        &mut state,
        inference_completed(20, 10, Some(30), Some(0.001), true),
    );

    // -- Check: latest values and the priced call.
    assert_eq!(state.status.tokens.latest_input_tokens, Some(20));
    assert_eq!(state.status.tokens.latest_output_tokens, Some(10));
    assert_eq!(state.status.tokens.latest_total_tokens, Some(30));
    assert_eq!(
        crate::test_support::cost_label(&state.status.tokens.session_cost).as_deref(),
        Some("$0.001")
    );

    // -- Exec: a second completion replaces the displayed total and sums the cost.
    reduce_llm(
        &mut state,
        inference_completed(5, 7, Some(12), Some(0.002), true),
    );

    // -- Check
    assert_eq!(state.status.tokens.latest_input_tokens, Some(5));
    assert_eq!(state.status.tokens.latest_output_tokens, Some(7));
    assert_eq!(state.status.tokens.latest_total_tokens, Some(12));
    assert_eq!(
        crate::test_support::cost_label(&state.status.tokens.session_cost).as_deref(),
        Some("$0.003")
    );

    // -- Setup & Fixtures: a busy state with a clean transcript.
    let mut busy = busy_state_with_clean_transcript();

    // -- Exec
    reduce_llm(&mut busy, inference_completed(4, 8, Some(12), None, false));

    // -- Check: tokens recorded, status line untouched.
    assert_eq!(busy.status.tokens.latest_input_tokens, Some(4));
    assert_eq!(busy.status.tokens.latest_output_tokens, Some(8));
    assert_eq!(busy.status.tokens.latest_total_tokens, Some(12));
    assert!(busy.status.message.status_line().is_empty());
    Ok(())
}

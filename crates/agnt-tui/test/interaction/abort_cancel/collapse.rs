//! Esc and the expanded thinking rail.
//!
//! A busy press folds the most recent expanded rail back to its one-liner before
//! it can reach the abort gesture, one rail per press. A live arm still confirms:
//! the collapse never swallows the second press of the cancel.

use super::*;

use crate::test_support::fold_record;
use agnt_runtime::protocol::events::{InferenceId, InferenceRecord, SessionRecord};

// region:    --- Test Support

/// Fold one settled rail into the transcript, returning its index.
fn fold_rail(state: &mut AppState, thinking: &str) -> Result<usize> {
    let record = SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference: InferenceId::mint(),
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(1_000),
    });
    let _ = fold_record(state, record);
    state
        .transcript
        .len()
        .checked_sub(1)
        .ok_or_else(|| "the rail must be pushed".into())
}

/// One Esc through the dispatch lane.
fn esc(state: &mut AppState, cancel_controller: &CancelController) -> bool {
    dispatch_terminal_event(
        state,
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(cancel_controller),
    )
}

/// One `Ctrl-t` through the dispatch lane: the rail toggle.
fn ctrl_t(state: &mut AppState) -> bool {
    dispatch_terminal_event(state, &TerminalEvent::Key(TerminalKey::CtrlT), None)
}

// endregion: --- Test Support

/// WHEN the turn is busy, a rail is expanded, and no arm is live, ONE Esc
/// collapses that rail and arms nothing.
#[test]
fn test_interaction_abort_cancel_esc_collapses_the_expanded_rail() -> Result<()> {
    // -- Setup & Fixtures: a running turn with one expanded rail.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let rail = fold_rail(&mut state, "a thought")?;
    assert!(ctrl_t(&mut state), "`Ctrl-t` opens the rail");
    assert!(state.transcript.is_reasoning_expanded(rail));
    assert_eq!(state.phase, UiPhase::Busy);

    // -- Exec
    let changed = esc(&mut state, &cancel_controller);

    // -- Check: the rail folded, and the press armed nothing.
    assert!(changed, "the collapse repaints");
    assert!(!state.transcript.is_reasoning_expanded(rail));
    assert_eq!(state.phase, UiPhase::Busy, "no abort arm that press");
    assert!(!state.abort.pending);
    assert_ne!(
        state.status.message.status_line(),
        ESC_ABORT_CONFIRM_STATUS,
        "the collapse prints no abort message"
    );
    assert!(!cancel_controller.is_cancel_requested());
    Ok(())
}

/// WHEN the turn is busy and its rails are all collapsed, ESC arms the abort
/// exactly as today.
#[test]
fn test_interaction_abort_cancel_esc_arms_when_no_rail_is_expanded() -> Result<()> {
    // -- Setup & Fixtures: a running turn with a rail the user never opened.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let rail = fold_rail(&mut state, "a thought")?;
    assert!(!state.transcript.is_reasoning_expanded(rail));

    // -- Exec
    let changed = esc(&mut state, &cancel_controller);

    // -- Check
    assert!(changed);
    assert_eq!(state.phase, UiPhase::AbortPending, "the press arms");
    assert!(state.abort.pending);
    assert_eq!(state.status.message.status_line(), ESC_ABORT_CONFIRM_STATUS);
    assert!(!state.transcript.is_reasoning_expanded(rail));
    assert!(!cancel_controller.is_cancel_requested());
    Ok(())
}

/// WHEN the arm is live, ESC confirms the cancel — the collapse never runs on
/// that press, so the two-press gesture keeps its meaning.
#[test]
fn test_interaction_abort_cancel_live_arm_confirms_over_the_expanded_rail() -> Result<()> {
    // -- Setup & Fixtures: an armed turn, then a rail opened on top of the arm.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let rail = fold_rail(&mut state, "a thought")?;
    esc(&mut state, &cancel_controller);
    assert_eq!(state.phase, UiPhase::AbortPending);
    assert!(ctrl_t(&mut state), "the toggle still opens the rail");
    assert!(state.transcript.is_reasoning_expanded(rail));

    // -- Exec
    let changed = esc(&mut state, &cancel_controller);

    // -- Check: the confirm won, and the rail is untouched.
    assert!(changed);
    assert!(
        cancel_controller.is_cancel_requested(),
        "a live arm still cancels"
    );
    assert!(
        state.transcript.is_reasoning_expanded(rail),
        "the collapse never runs on the confirming press"
    );
    Ok(())
}

/// WHEN the arm expired and a rail is expanded, ESC sweeps the arm and
/// collapses the rail — it does not re-arm that press.
#[test]
fn test_interaction_abort_cancel_expired_arm_then_collapse_rearms_nothing() -> Result<()> {
    // -- Setup & Fixtures: an armed turn whose window is over, rail expanded.
    let (mut state, cancel_controller) = busy_state_with_controller();
    state.abort.arm_window = std::time::Duration::ZERO;
    let rail = fold_rail(&mut state, "a thought")?;
    esc(&mut state, &cancel_controller);
    assert_eq!(state.phase, UiPhase::AbortPending);
    assert!(!state.abort.arm_live(), "the window is over");
    assert!(ctrl_t(&mut state));
    assert!(state.transcript.is_reasoning_expanded(rail));

    // -- Exec
    let changed = esc(&mut state, &cancel_controller);

    // -- Check: swept and collapsed, with no re-arm.
    assert!(changed);
    assert!(!cancel_controller.is_cancel_requested(), "nothing cancels");
    assert!(!state.abort.pending, "the expired arm is swept");
    assert_eq!(state.phase, UiPhase::Busy, "the press does not re-arm");
    assert!(!state.transcript.is_reasoning_expanded(rail));
    Ok(())
}

/// WHEN two rails are expanded, TWO presses collapse both, most recent first;
/// only a further press arms the abort.
#[test]
fn test_interaction_abort_cancel_esc_collapses_one_rail_per_press() -> Result<()> {
    // -- Setup & Fixtures: two expanded rails.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let first = fold_rail(&mut state, "first thought")?;
    let second = fold_rail(&mut state, "second thought")?;
    assert!(state.transcript.toggle_reasoning_at(first));
    assert!(ctrl_t(&mut state));
    assert!(state.transcript.is_reasoning_expanded(first));
    assert!(state.transcript.is_reasoning_expanded(second));

    // -- Exec & Check: the first press folds the most recent rail only.
    assert!(esc(&mut state, &cancel_controller));
    assert!(
        !state.transcript.is_reasoning_expanded(second),
        "the most recent rail folds first"
    );
    assert!(
        state.transcript.is_reasoning_expanded(first),
        "one rail per press"
    );
    assert_eq!(state.phase, UiPhase::Busy, "no arm yet");

    // -- Exec & Check: the second press folds the remaining rail.
    assert!(esc(&mut state, &cancel_controller));
    assert!(!state.transcript.is_reasoning_expanded(first));
    assert_eq!(state.phase, UiPhase::Busy, "still no arm");

    // -- Exec & Check: the third press advances to the abort gesture.
    assert!(esc(&mut state, &cancel_controller));
    assert_eq!(state.phase, UiPhase::AbortPending);
    assert!(state.abort.pending);
    Ok(())
}

/// WHEN the surface is idle, ESC keeps today's behavior and never collapses.
#[test]
fn test_interaction_abort_cancel_idle_esc_leaves_the_expanded_rail() -> Result<()> {
    // -- Setup & Fixtures: an idle surface with an expanded rail.
    let mut state = AppState::default();
    let cancel_controller = CancelController::default();
    let rail = fold_rail(&mut state, "a thought")?;
    assert!(ctrl_t(&mut state));
    assert_eq!(state.phase, UiPhase::Idle);
    assert_eq!(state.input.mode, InputMode::Insert);

    // -- Exec
    let changed = esc(&mut state, &cancel_controller);

    // -- Check: the plain mode exit, and the rail stays open.
    assert!(changed);
    assert_eq!(state.input.mode, InputMode::Normal);
    assert!(
        state.transcript.is_reasoning_expanded(rail),
        "an idle Esc never collapses"
    );
    assert!(!state.abort.pending);
    assert!(!cancel_controller.is_cancel_requested());
    Ok(())
}

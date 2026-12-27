//! The settle race: when the turn ends between the arming press and the
//! confirming one, the next idle Esc reports it once and changes nothing else.

use super::*;
use crate::test_support::fold_turn_completed;

/// WHEN the turn settles between the arming press and the confirming press, THE
/// next idle Esc SHALL show the settled notice and SHALL leave the input mode
/// alone.
#[test]
fn test_interaction_abort_cancel_settle_race_shows_finished_notice() -> Result<()> {
    // -- Setup & Fixtures: a running turn, armed by one Esc.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let _ = state.activate_next_prompt();
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );
    assert_eq!(state.phase, UiPhase::AbortPending);
    assert_eq!(state.input.mode, InputMode::Normal);

    // -- Exec: the turn settles before the confirming press.
    let settled = fold_turn_completed(&mut state);

    // -- Check: idle, unarmed, and the arm's status is gone.
    assert!(settled);
    assert_eq!(state.phase, UiPhase::Idle);
    assert!(!state.abort.pending);

    // -- Exec: the Esc that would have confirmed lands on an idle surface.
    let changed = state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );

    // -- Check: the notice, no cancel, and the mode is where it was.
    assert!(changed, "the notice must repaint");
    assert_eq!(state.status.message.status_line(), ESC_SETTLED_STATUS);
    assert_eq!(state.input.mode, InputMode::Normal);
    assert!(!cancel_controller.is_cancel_requested());

    // -- Setup & Fixtures: the same race, with the user back in insert mode.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let _ = state.activate_next_prompt();
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );
    fold_turn_completed(&mut state);
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Char('i')),
        Some(&cancel_controller),
    );
    assert_eq!(state.input.mode, InputMode::Insert);

    // -- Exec: the idle Esc arrives in insert mode.
    let changed = state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );

    // -- Check: the notice replaces the silent mode toggle.
    assert!(changed);
    assert_eq!(state.status.message.status_line(), ESC_SETTLED_STATUS);
    assert_eq!(
        state.input.mode,
        InputMode::Insert,
        "the settled notice must not change the input mode"
    );
    assert!(!cancel_controller.is_cancel_requested());
    Ok(())
}

/// WHEN one Esc displays the settled notice, THE outstanding flag is consumed:
/// the next Esc behaves per the idle criterion and the notice does not repeat.
#[test]
fn test_interaction_abort_cancel_settle_notice_is_consumed_once() -> Result<()> {
    // -- Setup & Fixtures: arm, settle, back to insert mode, one Esc for the
    // notice.
    let (mut state, cancel_controller) = busy_state_with_controller();
    let _ = state.activate_next_prompt();
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );
    fold_turn_completed(&mut state);
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Char('i')),
        Some(&cancel_controller),
    );
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );
    assert_eq!(state.status.message.status_line(), ESC_SETTLED_STATUS);

    // -- Exec: the next Esc.
    let changed = state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );

    // -- Check: the idle insert behavior — the mode exits, no second notice.
    assert!(changed);
    assert_eq!(state.input.mode, InputMode::Normal);
    assert_eq!(state.phase, UiPhase::Idle);

    // -- Exec: one more Esc in idle normal mode.
    let changed = state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );

    // -- Check: the notice is spent, so nothing is left to report.
    assert!(
        !changed,
        "a spent notice must not resurface on an idle normal Esc"
    );
    assert!(!cancel_controller.is_cancel_requested());
    Ok(())
}

/// WHEN the second Esc confirms the cancel, THE status line SHALL show
/// `Cancelling…` until the turn ends, and THE turn end SHALL clear it.
#[test]
fn test_interaction_abort_cancel_confirm_shows_cancelling_until_turn_end() -> Result<()> {
    // -- Setup & Fixtures: a running turn in normal mode, armed by one Esc.
    let (mut state, cancel_controller) = busy_state_with_controller();
    state.enter_normal_mode();
    state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );
    assert_eq!(state.phase, UiPhase::AbortPending);

    // -- Exec: the second Esc confirms the cancel.
    let changed = state.reduce_terminal_event(
        &TerminalEvent::Key(TerminalKey::Esc),
        Some(&cancel_controller),
    );

    // -- Check: the cancel is flagged and the marker is up.
    assert!(changed);
    assert!(cancel_controller.is_cancel_requested());
    assert_eq!(
        state.status.message.status_line(),
        ESC_CANCEL_PENDING_STATUS
    );

    // -- Exec: the turn ends.
    let settled = fold_turn_completed(&mut state);

    // -- Check: the marker leaves with the turn.
    assert!(settled);
    assert!(
        state.status.message.status_line().is_empty(),
        "the turn end clears the cancel marker"
    );
    Ok(())
}

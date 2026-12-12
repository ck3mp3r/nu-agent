use super::*;

use crate::interaction::reducer::{RenderInput, reduce};
use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord};

// region:    --- Test Support

/// Fold one settled reasoning block into `state`, so a rail exists.
fn fold_settled_thinking(
    state: &mut AppState,
    thinking: Option<&str>,
    redacted: bool,
    elapsed_millis: Option<u64>,
) {
    let record = SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference: InferenceId::mint(),
        thinking: thinking.map(str::to_string),
        redacted,
        elapsed_millis,
    });
    let _ = reduce(state, RenderInput::Record(&record), None);
}

/// The index of the rail in `state`'s transcript.
fn rail_index(state: &AppState) -> Result<usize> {
    state
        .transcript
        .entries()
        .iter()
        .position(|entry| {
            matches!(
                entry,
                agnt_render::transcript::entry::TranscriptEntry::Reasoning(_)
            )
        })
        .ok_or_else(|| "the fixture must hold a rail".into())
}

// endregion: --- Test Support

#[test]
fn escape_closes_info_panel_without_mode_regression() {
    let mut state = AppState::default();
    let _ = dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlP), None);
    let _ = dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Enter), None);
    assert_eq!(state.info_panel, Some(InfoPanel::Help));
    assert_eq!(state.input.mode, InputMode::Insert);

    let changed = dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Esc), None);
    assert!(changed);
    assert_eq!(state.info_panel, None);
    assert_eq!(state.input.mode, InputMode::Insert);
}

#[test]
fn help_panel_control_j_and_k_scroll_the_panel() {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.open_info_panel(crate::state::InfoPanel::Help);

    // -- Exec: Ctrl-J scrolls down one line.
    let changed =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlJ), None);

    // -- Check
    assert!(changed);
    assert_eq!(state.info_panel_scroll, 1);

    // -- Exec: Ctrl-K scrolls back up.
    let changed =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlK), None);

    // -- Check
    assert!(changed);
    assert_eq!(state.info_panel_scroll, 0);
}

/// WHEN the user presses `Ctrl-t` AND a thinking element exists, THE rail
/// TOGGLES inline from any mode, and pressing it again closes it.
#[test]
fn test_ctrl_t_toggles_the_current_rail_inline() -> Result<()> {
    // -- Setup & Fixtures: a settled rail, and the default insert mode.
    let mut state = AppState::default();
    fold_settled_thinking(&mut state, Some("line one\nline two"), false, Some(1_200));
    let rail = rail_index(&state)?;
    assert!(!state.transcript.is_reasoning_expanded(rail));

    // -- Exec: Ctrl-t opens it, in insert mode, without touching the mode.
    let changed =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlT), None);

    // -- Check
    assert!(changed, "opening a rail repaints");
    assert!(state.transcript.is_reasoning_expanded(rail));
    assert_eq!(state.input.mode, InputMode::Insert, "the mode is untouched");
    assert_eq!(state.info_panel, None, "no modal opens");

    // -- Exec & Check: the same key closes it again.
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlT), None);
    assert!(!state.transcript.is_reasoning_expanded(rail));
    Ok(())
}

/// A bare `t` is input, never an action: it types into the draft from insert
/// mode and changes no rail.
#[test]
fn test_bare_t_types_and_never_toggles_a_rail() -> Result<()> {
    // -- Setup & Fixtures: a settled rail and an insert-mode surface.
    let mut state = AppState::default();
    fold_settled_thinking(&mut state, Some("thinking"), false, Some(900));
    let rail = rail_index(&state)?;

    // -- Exec: the reducer's own view of a bare `t`.
    let changed = dispatch_terminal_event(
        &mut state,
        &TerminalEvent::Key(TerminalKey::Char('t')),
        None,
    );

    // -- Check: it is not a surface action, so nothing folds and no rail moves.
    assert!(
        !changed,
        "a typed letter is the textarea's, not the reducer's"
    );
    assert!(!state.transcript.is_reasoning_expanded(rail));
    assert_eq!(state.input.mode, InputMode::Insert);
    assert_eq!(state.info_panel, None);
    Ok(())
}

/// WHEN `Ctrl-t` fires with no thinking element at all, THE key DOES nothing.
#[test]
fn test_ctrl_t_with_no_rail_changes_nothing() -> Result<()> {
    // -- Setup & Fixtures: an empty transcript.
    let mut state = AppState::default();

    // -- Exec
    let changed =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlT), None);

    // -- Check
    assert!(!changed);
    Ok(())
}

#[test]
fn help_panel_scroll_table() {
    // Ctrl-N scrolls down.
    let mut state = AppState::default();
    state.open_info_panel(crate::state::InfoPanel::Help);
    assert_eq!(state.info_panel_scroll, 0);

    let changed =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlN), None);

    assert!(changed);
    assert_eq!(state.info_panel_scroll, 1);

    // Ctrl-P scrolls up.
    let mut state = AppState::default();
    state.open_info_panel(crate::state::InfoPanel::Help);
    state.info_panel_scroll = 3;

    let changed =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::CtrlP), None);

    assert!(changed);
    assert_eq!(state.info_panel_scroll, 2);

    // j is a no-op.
    let mut state = AppState::default();
    state.open_info_panel(crate::state::InfoPanel::Help);
    state.info_panel_scroll = 0;

    let _changed = dispatch_terminal_event(
        &mut state,
        &TerminalEvent::Key(TerminalKey::Char('j')),
        None,
    );

    assert_eq!(state.info_panel_scroll, 0);
}

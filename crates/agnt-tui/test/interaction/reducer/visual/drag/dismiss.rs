//! What the gesture leaves behind and what ends it: a click on a thinking rail
//! (Q10), the one-selection-at-a-time rules (Q6), and the keys that dismiss the
//! highlight (Q14).

use super::*;

#[test]
fn test_mouse_click_toggles_a_thinking_rail_and_otherwise_leaves_nothing() -> Result<()> {
    // -- Setup & Fixtures: a settled rail first, then an answer line under it.
    let mut state = rail_state()?;
    let rail_row = u16::try_from(block_row(&state, 0)?)?;
    let answer_row = u16::try_from(block_row(&state, 1)?)?;

    // -- Exec: a click on the message row below the rail.
    fold_click(&mut state, 1, answer_row);

    // -- Check: no selection survives the click, and no rail opened.
    assert!(
        state.scroll.cell_selection.is_none(),
        "a click leaves no selection"
    );
    assert!(!state.transcript.is_reasoning_expanded(0));

    // -- Exec: a click on the rail row itself.
    let changed = fold_click(&mut state, 1, rail_row);

    // -- Check: the rail toggles, the selection is gone, the mode is untouched.
    assert!(changed);
    assert!(
        state.transcript.is_reasoning_expanded(0),
        "a click toggles the rail"
    );
    assert!(state.scroll.cell_selection.is_none());
    assert_eq!(state.input.mode, InputMode::Normal);
    Ok(())
}

#[test]
fn test_mouse_press_clears_the_keyboard_row_selection_and_keeps_the_mode() -> Result<()> {
    // -- Setup & Fixtures: a keyboard Visual selection on the third row.
    let mut state = drag_state(InputMode::Normal, 10);
    state.scroll.pane_focus = PaneFocus::Transcript;
    state.scroll.cursor_visual_row = 2;
    assert!(state.reduce(
        UiInput::KeyPressed {
            key: Key::Char('v'),
        },
        None,
    ));
    assert_eq!(state.input.mode, InputMode::Visual);
    assert!(
        state.scroll.selection.is_some(),
        "the keyboard selection is up"
    );

    // -- Exec: a mouse press on the same row.
    assert!(fold_press(&mut state, 5, 2));

    // -- Check: one selection at a time (Q6) and no mode change (Q2).
    assert!(
        state.scroll.selection.is_none(),
        "the press clears the row selection"
    );
    assert!(state.scroll.cell_selection.is_some());
    assert_eq!(
        state.input.mode,
        InputMode::Visual,
        "the mode is the keyboard's"
    );
    Ok(())
}

#[test]
fn test_escape_clears_the_mouse_selection_and_ends_the_press() -> Result<()> {
    // -- Setup & Fixtures: a selection the press and drag built, in normal mode.
    let mut state = drag_state(InputMode::Normal, 10);
    assert!(fold_press(&mut state, 5, 2));
    assert!(fold_drag(&mut state, 8, 5));

    // -- Exec
    let changed = state.reduce(UiInput::KeyPressed { key: Key::Esc }, None);

    // -- Check: the selection clears and nothing else happened on that press (Q14).
    assert!(changed);
    assert!(state.scroll.cell_selection.is_none());
    assert!(state.scroll.selection.is_none());
    assert_eq!(
        state.input.mode,
        InputMode::Normal,
        "Esc left the mode alone"
    );
    assert!(state.status.message.status_line().is_empty());
    assert!(!state.quit_requested);
    Ok(())
}

#[test]
fn test_any_other_key_dismisses_the_highlight_and_still_acts() -> Result<()> {
    // -- Setup & Fixtures: a selection the press anchored, with the transcript
    // focused so `v` can enter Visual.
    let mut state = drag_state(InputMode::Normal, 10);
    assert!(fold_press(&mut state, 5, 2));
    assert!(state.scroll.cell_selection.is_some());

    // -- Exec: the keyboard's own `v`.
    let changed = state.reduce(
        UiInput::KeyPressed {
            key: Key::Char('v'),
        },
        None,
    );

    // -- Check: the highlight is gone and the key did its own work (Q6, Q14).
    assert!(changed);
    assert!(
        state.scroll.cell_selection.is_none(),
        "the key dismisses the highlight"
    );
    assert_eq!(
        state.input.mode,
        InputMode::Visual,
        "`v` still enters Visual"
    );
    assert!(
        state.scroll.selection.is_some(),
        "and anchors the row selection"
    );
    Ok(())
}

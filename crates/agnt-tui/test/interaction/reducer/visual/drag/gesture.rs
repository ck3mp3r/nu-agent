//! The gesture's three arms: a press that anchors a cell and leaves the mode
//! alone, a drag that extends, a release that finalizes, plus the modal gates
//! and the terminal-event path.

use super::*;

#[test]
fn test_mouse_press_anchors_a_cell_and_leaves_the_mode_alone() -> Result<()> {
    // -- Setup & Fixtures: the same press under every input mode.
    for mode in [InputMode::Insert, InputMode::Normal, InputMode::Visual] {
        let mut state = drag_state(mode, 10);
        assert_ne!(state.scroll.pane_focus, PaneFocus::Transcript);

        // -- Exec: a press over the third row.
        let changed = fold_press(&mut state, 5, 2);

        // -- Check: the transcript takes the focus, the tail clears, the cell is
        // anchored, and the mode never moved (Q2).
        assert!(changed, "{mode:?}");
        assert_eq!(state.input.mode, mode, "a press never changes the mode");
        assert_eq!(state.scroll.pane_focus, PaneFocus::Transcript);
        assert!(!state.scroll.following_tail);
        let sel = state
            .scroll
            .cell_selection
            .ok_or("a selection should exist")?;
        assert_eq!(sel.anchor.plan_row, 2);
        assert_eq!(sel.anchor.column, 5);
        assert_eq!(sel.cursor, sel.anchor);
    }
    Ok(())
}

#[test]
fn test_mouse_drag_extends_to_the_hit_cell_every_step() -> Result<()> {
    // -- Setup & Fixtures: a press on the third row of a normal-mode surface.
    let mut state = drag_state(InputMode::Normal, 10);
    assert!(fold_press(&mut state, 5, 2));

    // -- Exec: two drag steps further down.
    assert!(fold_drag(&mut state, 8, 5));
    assert!(fold_drag(&mut state, 3, 8));

    // -- Check: the anchor stays and the cursor follows the pointer's last cell.
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.anchor.column, 5);
    assert_eq!(sel.cursor.plan_row, 8);
    assert_eq!(sel.cursor.column, 3);
    assert_eq!(
        state.input.mode,
        InputMode::Normal,
        "a drag never changes the mode"
    );

    // -- Exec & Check: a drag onto the same cell again changes nothing.
    assert!(!fold_drag(&mut state, 3, 8), "a repeat drag is a no-op");
    Ok(())
}

#[test]
fn test_mouse_release_after_a_drag_finalizes_and_toggles_no_rail() -> Result<()> {
    // -- Setup & Fixtures: a settled reasoning rail first, then an answer line.
    let mut state = rail_state()?;
    let rail_row = u16::try_from(block_row(&state, 0)?)?;

    // -- Exec: a press inside the rail's head, a drag along its content, and the
    // release.
    assert!(fold_press(&mut state, 4, rail_row));
    assert!(fold_drag(&mut state, 8, rail_row));
    fold_release(&mut state, 8, rail_row);

    // -- Check: the rail stayed shut (Q10) and the selection finalized (Q1).
    assert!(!state.transcript.is_reasoning_expanded(0));
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, usize::from(rail_row));
    assert_eq!(sel.anchor.column, 6, "the row's first content column");
    assert_eq!(sel.cursor.column, 8);
    assert_eq!(state.input.mode, InputMode::Normal);
    Ok(())
}

#[test]
fn test_mouse_gesture_gates_leave_the_state_alone() -> Result<()> {
    // -- Setup & Fixtures: an open info panel owns the gesture.
    let mut state = drag_state(InputMode::Normal, 10);
    state.open_info_panel(InfoPanel::Help);

    // -- Exec & Check
    assert!(!fold_press(&mut state, 5, 2));
    assert!(!fold_drag(&mut state, 5, 3));
    assert!(state.scroll.cell_selection.is_none());

    // -- Setup & Fixtures: a modal picker owns the gesture.
    let mut state = drag_state(InputMode::Normal, 10);
    state.picker.open(ActivePicker::CommandPalette);

    // -- Exec & Check
    assert!(!fold_press(&mut state, 5, 2));
    assert!(state.scroll.cell_selection.is_none());

    // -- Setup & Fixtures: a permission card owns the gesture.
    let mut state = drag_state(InputMode::Normal, 10);
    open_permission_card(&mut state);

    // -- Exec & Check
    assert!(!fold_press(&mut state, 5, 2));
    assert_eq!(state.input.mode, InputMode::Normal);
    assert!(state.scroll.cell_selection.is_none());

    // -- Setup & Fixtures: a busy turn owns the gesture.
    let mut state = drag_state(InputMode::Normal, 10);
    state.phase = UiPhase::Busy;

    // -- Exec & Check
    assert!(!fold_press(&mut state, 5, 2));
    assert!(state.scroll.cell_selection.is_none());

    // -- Setup & Fixtures: a point outside the transcript pane.
    let mut state = drag_state(InputMode::Normal, 10);

    // -- Exec & Check: a press off the pane anchors nothing, and a drag or release
    // with no gesture in flight changes nothing either.
    assert!(!fold_press(&mut state, 5, 40));
    assert!(!fold_drag(&mut state, 5, 40));
    assert!(!fold_release(&mut state, 5, 40));
    assert!(state.scroll.cell_selection.is_none());

    // -- Setup & Fixtures: a boot chrome row names no transcript entry.
    let mut state = drag_state(InputMode::Normal, 10);
    state.scroll.chrome_rows = 2;

    // -- Exec & Check
    assert!(!fold_press(&mut state, 5, 1));
    assert!(state.scroll.cell_selection.is_none());

    // -- Setup & Fixtures: the inline slash list passes the press through.
    let mut state = drag_state(InputMode::Normal, 10);
    state.picker.open(ActivePicker::InlineSlash);

    // -- Exec & Check
    assert!(fold_press(&mut state, 5, 2));
    assert!(state.scroll.cell_selection.is_some());
    Ok(())
}

#[test]
fn test_mouse_gesture_from_the_terminal_event_path() -> Result<()> {
    // -- Setup & Fixtures: a rendered transcript in a normal-mode surface.
    let mut state = drag_state(InputMode::Normal, 10);

    // -- Exec: the press, the drag, and the release arrive as terminal events.
    assert!(state.reduce_terminal_event(
        &TerminalEvent::Press {
            column: 5,
            row: 2,
            shift: false,
        },
        None,
    ));
    assert!(state.reduce_terminal_event(&TerminalEvent::Drag { column: 6, row: 4 }, None));
    state.reduce_terminal_event(&TerminalEvent::Release { column: 6, row: 4 }, None);

    // -- Check: the selection spans the pressed and the released cells, and the
    // mode stayed as it was (Q2).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.anchor.column, 5);
    assert_eq!(sel.cursor.plan_row, 4);
    assert_eq!(sel.cursor.column, 6);
    assert_eq!(state.input.mode, InputMode::Normal);
    Ok(())
}

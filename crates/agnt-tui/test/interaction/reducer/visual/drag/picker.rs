//! A left click inside an open picker's painted table: the click map the frame
//! published names the row under the cell, so the selection moves to that row
//! and a section head or a cell off the body selects nothing.

use super::*;

use crate::state::PickerTableHit;

/// An agent picker open on three options, with the click map a frame would
/// publish: the body covers rows 4..=6, one option per row.
fn picker_state_with_hit() -> Result<AppState> {
    let mut state = drag_state(InputMode::Normal, 0);
    state.set_picker_options(
        ActivePicker::Agent,
        vec![
            agent_option("alpha"),
            agent_option("beta"),
            agent_option("gamma"),
        ],
    );
    state.picker.open(ActivePicker::Agent);
    state.picker.set_table_hit(Some(PickerTableHit {
        body: Rect::new(2, 4, 20, 3),
        options: vec![Some(0), Some(1), Some(2)],
    }));
    Ok(state)
}

/// One agent picker option carrying `name` as its label.
fn agent_option(name: &str) -> agnt_runtime::protocol::picker::AgentPickerOption {
    agnt_runtime::protocol::picker::AgentPickerOption {
        name: name.to_string(),
        description: None,
        display: name.to_string(),
        builtin: false,
    }
}

/// The open picker's selection.
fn selection(state: &AppState) -> Result<usize> {
    Ok(state
        .picker
        .active_state()
        .ok_or("should have an open picker")?
        .selection)
}

/// WHEN a left click lands on a painted data row, THEN the picker selection
/// SHALL move to that row and the fold SHALL report the change.
#[test]
fn test_picker_click_selects_the_option_under_the_cell() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = picker_state_with_hit()?;
    assert_eq!(selection(&state)?, 0);

    // -- Exec: the second body row.
    let changed = fold_press(&mut state, 5, 5);

    // -- Check
    assert!(changed, "moving the selection must report a change");
    assert_eq!(
        selection(&state)?,
        1,
        "the second body row selects the second option"
    );

    // -- Exec: a press on the row already selected changes nothing.
    let again = fold_press(&mut state, 5, 5);

    // -- Check
    assert!(!again, "a press on the selected row changes nothing");
    assert_eq!(selection(&state)?, 1);

    // -- Exec: the first body row.
    let _ = fold_press(&mut state, 5, 4);
    assert_eq!(selection(&state)?, 0, "the first body row selects index 0");
    Ok(())
}

/// WHEN a left click lands on a section head row, THEN the selection SHALL stay
/// where it was and the fold SHALL report nothing.
#[test]
fn test_picker_click_on_a_head_row_keeps_the_selection() -> Result<()> {
    // -- Setup & Fixtures: the top body row is a head, the two below are data.
    let mut state = drag_state(InputMode::Normal, 0);
    state.set_picker_options(
        ActivePicker::Agent,
        vec![agent_option("alpha"), agent_option("beta")],
    );
    state.picker.open(ActivePicker::Agent);
    state.picker.set_table_hit(Some(PickerTableHit {
        body: Rect::new(2, 4, 20, 3),
        options: vec![None, Some(0), Some(1)],
    }));

    // -- Exec
    let changed = fold_press(&mut state, 5, 4);

    // -- Check
    assert!(!changed, "a head row selects nothing");
    assert_eq!(selection(&state)?, 0, "the selection stays where it was");

    // -- Exec: the data row under the head still selects.
    let changed = fold_press(&mut state, 5, 6);
    assert!(changed);
    assert_eq!(selection(&state)?, 1);
    Ok(())
}

/// WHEN a left click lands outside the painted body, THEN nothing moves: the
/// picker stays open on its selection.
#[test]
fn test_picker_click_outside_the_body_changes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = picker_state_with_hit()?;

    // -- Exec & Check: above the body, right of the body, below it.
    for (column, row) in [(5, 3), (30, 5), (5, 7)] {
        let changed = fold_press(&mut state, column, row);
        assert!(!changed, "a press at ({column}, {row}) changes nothing");
        assert_eq!(selection(&state)?, 0);
        assert!(
            state.picker.active().is_some(),
            "the picker stays open at ({column}, {row})"
        );
    }
    Ok(())
}

/// WHEN no picker is open, THEN a published click map answers nothing and the
/// transcript gesture routing is unchanged.
#[test]
fn test_picker_click_with_no_picker_open_is_not_a_row_select() -> Result<()> {
    // -- Setup & Fixtures: an idle transcript with a stale click map published.
    let mut state = drag_state(InputMode::Normal, 10);
    state.picker.set_table_hit(Some(PickerTableHit {
        body: Rect::new(2, 4, 20, 3),
        options: vec![Some(0), Some(1), Some(2)],
    }));

    // -- Exec: the press lands on the transcript through the plain gesture path.
    let changed = fold_press(&mut state, 5, 5);

    // -- Check: the transcript's own selection, not a picker row.
    assert!(changed, "the transcript press still anchors a selection");
    assert!(state.scroll.cell_selection.is_some());
    assert!(state.picker.active().is_none());
    Ok(())
}

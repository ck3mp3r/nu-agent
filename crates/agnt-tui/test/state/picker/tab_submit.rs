use super::*;
use crate::interaction::input::Key;

/// Tab submits the highlighted row of the command palette, exactly as Enter
/// does. The shared `query_picker` Enter arm in `state/picker/container.rs`
/// serves the palette and the model, agent, session, and theme pickers at once.
#[test]
fn picker_tab_submits_the_highlighted_palette_row() -> Result<()> {
    // -- Setup & Fixtures: the palette open on the Models row.
    let mut state = AppState::default();
    open_command_palette_for_test(&mut state);
    for _ in 0..5 {
        state.picker.handle_key(Key::Down, &Default::default());
    }

    // -- Exec
    let outcome = state.picker.handle_key(Key::Tab, &Default::default());

    // -- Check: the highlighted row's own action is submitted.
    assert!(
        matches!(
            outcome,
            PickerKeyOutcome::Submit(SubmitAction::Command(CommandPaletteAction::Models))
        ),
        "Tab must submit the highlighted Models row"
    );
    Ok(())
}

/// Tab with no selectable row closes the palette, the path Enter's
/// no-selection arm takes: no panel opens and no launch request is queued.
#[test]
fn picker_tab_closes_a_palette_with_no_selection() -> Result<()> {
    // -- Setup & Fixtures: the palette narrowed to zero rows.
    let mut state = AppState::default();
    open_command_palette_for_test(&mut state);
    type_query(&mut state, "zzz")?;

    // -- Exec
    let outcome = state.picker.handle_key(Key::Tab, &Default::default());

    // -- Check
    assert!(matches!(outcome, PickerKeyOutcome::Consumed(true)));
    assert_eq!(state.picker.active(), None, "palette should close");
    Ok(())
}

/// Tab submits the highlighted model row through the same shared arm; the
/// Agent, Session, and Theme pickers route there too.
#[test]
fn picker_tab_submits_the_highlighted_model_row() -> Result<()> {
    // -- Setup & Fixtures: the model picker open, moved to its second row.
    let mut state = AppState::default();
    state.set_picker_options(ActivePicker::Model, test_model_options());
    state.picker.open(ActivePicker::Model);
    let first = selected_id(&state)?;
    state.picker.handle_key(Key::Down, &Default::default());
    let highlighted = selected_id(&state)?;
    assert_ne!(highlighted, first, "the move should land on the second row");

    // -- Exec
    let outcome = state.picker.handle_key(Key::Tab, &Default::default());

    // -- Check
    assert!(
        matches!(
            outcome,
            PickerKeyOutcome::Submit(SubmitAction::Switch(SwitchRequest::Model(ref id)))
                if *id == highlighted
        ),
        "Tab must submit the highlighted model row"
    );
    Ok(())
}

/// Through the real terminal event path, Tab on the palette's Models row
/// reaches the same result as Enter: the model picker opens.
#[test]
fn picker_tab_dispatches_the_palette_launch_like_enter() -> Result<()> {
    // -- Setup & Fixtures: two palettes, each moved down to the Models row.
    let mut enter = AppState::default();
    let mut tab = AppState::default();
    for state in [&mut enter, &mut tab] {
        open_command_palette_for_test(state);
        for _ in 0..5 {
            state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Down), None);
        }
    }

    // -- Exec
    let enter_changed = enter.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);
    let tab_changed = tab.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Tab), None);

    // -- Check
    assert!(enter_changed, "Enter should be consumed by the palette");
    assert_eq!(tab_changed, enter_changed, "Tab must match Enter");
    assert_eq!(
        tab.picker.render_kind(),
        Some(PickerRenderKind::Model),
        "Tab must open the model picker the Models row launches"
    );
    assert_eq!(
        tab.picker.render_kind(),
        enter.picker.render_kind(),
        "Tab and Enter must reach the same picker"
    );
    Ok(())
}

// region:    --- Test Support

fn selected_id(state: &AppState) -> Result<String> {
    Ok(state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .selected()
        .ok_or("should have a highlighted row")?
        .id
        .clone())
}

// endregion: --- Test Support

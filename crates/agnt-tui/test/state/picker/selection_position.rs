use super::*;

/// `position_selection` moves the selection to the matching id and leaves it
/// unchanged on no match; the Models action positions on the active identity.
#[test]
fn position_selection_matching_id() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.set_picker_options(ActivePicker::Model, test_model_options());
    state.picker.open(ActivePicker::Model);

    // -- Exec
    state.picker.position_selection("openai/gpt-4o-mini");

    // -- Check: the selection moves to the matching option.
    assert_eq!(
        state
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .selection,
        1
    );

    // -- Exec & Check: no match leaves the selection unchanged.
    state
        .picker
        .active_state_mut()
        .ok_or("picker should be open")?
        .selection = 1;
    state.picker.position_selection("no/such-model");
    assert_eq!(
        state
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .selection,
        1
    );

    // -- Setup & Fixtures: the Models action with a matching active identity.
    let mut matching = AppState::default();
    matching.status.identity.active_model = agnt_kernel::ActiveModel::new("openai/gpt-4o-mini");
    matching.set_picker_options(ActivePicker::Model, test_model_options());

    // -- Exec
    fold_control(
        &mut matching,
        &ControlCommand::SharedUiAction {
            action: SharedUiAction::Models,
        },
    );
    matching.drain_launch_requests();

    // -- Check: the selection lands on the active identity row.
    assert_eq!(
        matching
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .selection,
        1
    );

    // -- Setup & Fixtures: the Models action with no matching identity.
    let mut no_match = AppState::default();
    no_match.status.identity.active_model = agnt_kernel::ActiveModel::new("no/such-model");
    no_match.set_picker_options(ActivePicker::Model, test_model_options());

    // -- Exec
    fold_control(
        &mut no_match,
        &ControlCommand::SharedUiAction {
            action: SharedUiAction::Models,
        },
    );
    no_match.drain_launch_requests();

    // -- Check: the selection stays at 0.
    assert_eq!(
        no_match
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .selection,
        0
    );
    Ok(())
}

use super::*;

/// Opening the model picker queues the refresh hand the orchestrator answers.
#[test]
fn test_picker_model_refresh_emits_on_open() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    open_shared_ui_action(&mut state, SharedUiAction::Models);

    // -- Check: the refresh hand is waiting.
    assert!(state.take_next_model_picker_refresh_request().is_some());
    Ok(())
}

/// A fresh catalog replaces the picker rows, sorted by the row sort keys.
#[test]
fn test_picker_model_refresh_installs_sorted_rows() -> Result<()> {
    // -- Setup & Fixtures: a stale catalog that the refresh must replace.
    let mut state = AppState::default();
    state.set_picker_options(ActivePicker::Model, test_model_options());
    open_shared_ui_action(&mut state, SharedUiAction::Models);
    let reply = state
        .take_next_model_picker_refresh_request()
        .ok_or("the model picker queues its refresh hand")?;

    // -- Exec: the orchestrator answers the hand, in no particular order.
    reply.try_send(vec![
        model_option("openai", "zeta", false),
        model_option("openai", "beta", true),
        model_option("openai", "alpha", true),
        model_option("anthropic", "claude", false),
    ])?;
    state.poll_picker_replies();

    // -- Check: provider first, then configured rows, then identity.
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker state should exist")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(
        ids,
        vec![
            "anthropic/claude",
            "openai/alpha",
            "openai/beta",
            "openai/zeta"
        ]
    );
    Ok(())
}

/// An empty reply keeps the rows the picker already holds.
#[test]
fn test_picker_model_refresh_keeps_rows_on_empty() -> Result<()> {
    // -- Setup & Fixtures: rows the picker already holds.
    let mut state = AppState::default();
    state.set_picker_options(ActivePicker::Model, test_model_options());
    open_shared_ui_action(&mut state, SharedUiAction::Models);
    let reply = state
        .take_next_model_picker_refresh_request()
        .ok_or("the model picker queues its refresh hand")?;

    // -- Exec: the orchestrator answers with no rows at all.
    reply.try_send(Vec::new())?;
    state.poll_picker_replies();

    // -- Check: the held rows are still there.
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker state should exist")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(
        ids,
        vec!["anthropic/claude-3-5-sonnet", "openai/gpt-4o-mini"]
    );
    Ok(())
}

/// Confirming the Models launcher row in the command palette queues the hand too.
#[test]
fn test_picker_model_refresh_covers_palette_path() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec: Ctrl-P opens the palette, five rows down lands on Models.
    let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::CtrlP), None);
    for _ in 0..5 {
        let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Down), None);
    }
    let selected = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .selected()
        .ok_or("should have a selection")?;
    assert_eq!(selected.id, "Models");
    let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);

    // -- Check: the model picker is open and the refresh hand is waiting.
    assert_eq!(state.picker.render_kind(), Some(PickerRenderKind::Model));
    assert!(state.take_next_model_picker_refresh_request().is_some());
    Ok(())
}

/// Opening another shared action does not queue a model refresh.
#[test]
fn test_picker_model_refresh_ignores_other_actions() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    open_shared_ui_action(&mut state, SharedUiAction::Agents);
    open_shared_ui_action(&mut state, SharedUiAction::Sessions);
    open_shared_ui_action(&mut state, SharedUiAction::Themes);

    // -- Check
    assert!(state.take_next_model_picker_refresh_request().is_none());
    Ok(())
}

// region:    --- Test Support

/// Fold one shared UI action through the control fold and apply the launch it
/// queues, exactly as the live surface does.
fn open_shared_ui_action(state: &mut AppState, action: SharedUiAction) {
    fold_control(state, &ControlCommand::SharedUiAction { action });
    state.drain_launch_requests();
}

/// One model row with the fields this suite does not vary left empty.
fn model_option(provider: &str, model: &str, configured: bool) -> ModelPickerOption {
    let identity = format!("{provider}/{model}");
    let display = format!("{provider} / {model}");
    ModelPickerOption {
        provider: provider.to_string(),
        model: model.to_string(),
        identity,
        display,
        active: false,
        context_window: None,
        max_output: None,
        cost: None,
        configured,
        provider_display_name: provider.to_string(),
        levels: Vec::new(),
    }
}

// endregion: --- Test Support

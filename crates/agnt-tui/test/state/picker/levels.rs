//! The level popup: the model picker's second step.

use super::*;

use crate::state::{PickerKeyOutcome, SubmitAction};

use agnt_kernel::ActiveModel;

/// A model row for `openai/<name>` that lists `levels`.
fn levelled_model(name: &str, levels: &[&str]) -> ModelPickerOption {
    let levels: Vec<String> = levels.iter().map(|level| (*level).to_string()).collect();
    ModelPickerOption {
        provider: "openai".to_string(),
        model: name.to_string(),
        identity: format!("openai/{name}"),
        display: format!("openai / {name}"),
        active: false,
        context_window: None,
        max_output: None,
        configured: false,
        provider_display_name: String::new(),
        cost: None,
        levels,
    }
}

/// The level popup's row ids, in listed order.
fn level_row_ids(state: &AppState) -> Result<Vec<String>> {
    Ok(state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|option| option.id.clone())
        .collect())
}

/// Confirm the row whose identity is `identity`, which the model picker must
/// already hold.
fn confirm_model(state: &mut AppState, identity: &str) -> Result<()> {
    state.picker.position_selection(identity);
    let changed = dispatch_terminal_event(state, &TerminalEvent::Key(TerminalKey::Enter), None);
    if !changed {
        return Err(format!("{identity} confirm should repaint or submit").into());
    }
    Ok(())
}

// region:    --- Opening the level popup

/// A model that lists levels opens the level popup: Default first, then the
/// levels in catalog order, `none` included.
#[test]
fn test_picker_levelled_model_opens_the_level_popup_in_catalog_order() -> Result<()> {
    // -- Setup & Fixtures: the gpt-5.4 shape lists `none` first.
    let mut state = AppState::default();
    state.set_picker_options(
        ActivePicker::Model,
        vec![levelled_model("gpt-5.4", &["none", "low", "high"])],
    );
    state.picker.open(ActivePicker::Model);

    // -- Exec
    confirm_model(&mut state, "openai/gpt-5.4")?;

    // -- Check
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::ModelLevel),
        "a levelled model must open the level popup"
    );
    assert_eq!(
        level_row_ids(&state)?,
        vec![
            "openai/gpt-5.4".to_string(),
            "openai/gpt-5.4#none".to_string(),
            "openai/gpt-5.4#low".to_string(),
            "openai/gpt-5.4#high".to_string(),
        ],
        "Default comes first, then the levels in catalog order"
    );
    assert_eq!(
        state
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .options[0]
            .display,
        "Default"
    );
    assert_eq!(
        state.take_next_switch_request(),
        None,
        "opening the popup must not dispatch a switch"
    );
    Ok(())
}

/// A model with no listed levels dispatches the switch straight away.
#[test]
fn test_picker_plain_model_dispatches_the_bare_identity() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.set_picker_options(ActivePicker::Model, vec![levelled_model("gpt-4", &[])]);
    state.picker.open(ActivePicker::Model);

    // -- Exec
    confirm_model(&mut state, "openai/gpt-4")?;

    // -- Check
    assert_eq!(
        state.picker.render_kind(),
        None,
        "a plain model closes the picker instead of opening a popup"
    );
    assert_eq!(
        state.take_next_switch_request(),
        Some(SwitchRequest::Model("openai/gpt-4".to_string()))
    );
    Ok(())
}

// endregion: --- Opening the level popup

// region:    --- Confirm

/// Confirming Default sends the bare identity; confirming a level sends the
/// suffixed one — `#none` included, which selects reasoning off.
#[test]
fn test_picker_level_confirm_sends_default_or_the_suffixed_identity() -> Result<()> {
    for (row, expected) in [
        ("openai/gpt-5.4", "openai/gpt-5.4"),
        ("openai/gpt-5.4#none", "openai/gpt-5.4#none"),
        ("openai/gpt-5.4#high", "openai/gpt-5.4#high"),
    ] {
        // -- Setup & Fixtures
        let mut state = AppState::default();
        state.set_picker_options(
            ActivePicker::Model,
            vec![levelled_model("gpt-5.4", &["none", "high"])],
        );
        state.picker.open(ActivePicker::Model);
        confirm_model(&mut state, "openai/gpt-5.4")?;
        state.picker.position_selection(row);

        // -- Exec
        let changed =
            dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Enter), None);

        // -- Check
        assert!(changed, "{row} confirm should submit");
        assert_eq!(
            state.take_next_switch_request(),
            Some(SwitchRequest::Model(expected.to_string())),
            "{row} must carry its own identity"
        );
        assert_eq!(
            state.picker.render_kind(),
            None,
            "{row} closes every picker"
        );
    }
    Ok(())
}

// endregion: --- Confirm

// region:    --- Esc and highlight

/// Esc in the level popup returns to the model list with its selection kept:
/// confirming again opens the same popup on the same row, and the switch it
/// then dispatches is the identity the popup had preselected.
#[test]
fn test_picker_esc_in_the_level_popup_returns_to_the_model_list() -> Result<()> {
    // -- Setup & Fixtures: two models, the second selected and run at `low`.
    let mut state = AppState::default();
    state.status.identity.active_model = ActiveModel {
        model: "openai/gpt-5.5".to_string(),
        level: Some("low".to_string()),
    };
    state.set_picker_options(
        ActivePicker::Model,
        vec![
            levelled_model("gpt-5.4", &["none", "high"]),
            levelled_model("gpt-5.5", &["low"]),
        ],
    );
    state.picker.open(ActivePicker::Model);
    confirm_model(&mut state, "openai/gpt-5.5")?;
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::ModelLevel)
    );
    let preselected = state
        .picker
        .active_state()
        .ok_or("the level popup should be open")?
        .selected()
        .ok_or("the level popup should preselect a row")?;

    // -- Exec: Esc steps back, and confirming again reopens the same popup.
    let changed = dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Esc), None);
    assert!(changed);
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::Model),
        "Esc steps back to the model list"
    );
    assert_eq!(
        state.take_next_switch_request(),
        None,
        "Esc must not dispatch a switch"
    );
    let reopened =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Enter), None);
    assert!(reopened);

    // -- Check: the reopened popup sits on the row it preselected, and that
    // row's confirm dispatches its own identity.
    let reselected = state
        .picker
        .active_state()
        .ok_or("the level popup should be open")?
        .selected()
        .ok_or("the level popup should preselect a row")?;
    assert_eq!(
        reselected.id, preselected.id,
        "the model selection was preserved across Esc"
    );
    let submitted =
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Enter), None);
    assert!(submitted);
    assert_eq!(
        state.take_next_switch_request(),
        Some(SwitchRequest::Model(preselected.id.clone())),
        "the same model identity reports after Esc and a second confirm"
    );
    Ok(())
}

/// The level popup highlights the active identity's level, `#none` included,
/// and falls back to Default when the level matches no listed level.
#[test]
fn test_picker_level_popup_preselects_the_active_level() -> Result<()> {
    for (active, expected_row) in [
        (
            ActiveModel {
                model: "openai/gpt-5.4".to_string(),
                level: Some("high".to_string()),
            },
            "openai/gpt-5.4#high",
        ),
        (
            ActiveModel {
                model: "openai/gpt-5.4".to_string(),
                level: Some("none".to_string()),
            },
            "openai/gpt-5.4#none",
        ),
        (ActiveModel::new("openai/gpt-5.4"), "openai/gpt-5.4"),
        (
            ActiveModel {
                model: "openai/gpt-5.4".to_string(),
                level: Some("max".to_string()),
            },
            "openai/gpt-5.4",
        ),
    ] {
        // -- Setup & Fixtures
        let mut state = AppState::default();
        state.status.identity.active_model = active.clone();
        state.set_picker_options(
            ActivePicker::Model,
            vec![levelled_model("gpt-5.4", &["none", "low", "high"])],
        );
        state.picker.open(ActivePicker::Model);
        confirm_model(&mut state, "openai/gpt-5.4")?;

        // -- Check
        let options = state.picker.active_state().ok_or("picker should be open")?;
        let selected = options
            .options
            .get(options.selection)
            .ok_or("the popup always has rows")?;
        assert_eq!(
            selected.id,
            expected_row,
            "{} must preselect {expected_row}",
            active.identity()
        );
    }
    Ok(())
}

// endregion: --- Esc and highlight

// region:    --- Query and dispatch seam

/// Type-ahead in the level popup matches the level words; the model list
/// keeps one row per model.
#[test]
fn test_picker_level_popup_query_matches_level_words() -> Result<()> {
    // -- Setup & Fixtures: two models, one levelled.
    let mut state = AppState::default();
    state.set_picker_options(
        ActivePicker::Model,
        vec![
            levelled_model("gpt-5.4", &["none", "low", "high"]),
            levelled_model("gpt-4", &[]),
        ],
    );
    let models = state
        .picker
        .entries
        .iter()
        .find(|entry| entry.kind == ActivePicker::Model)
        .ok_or("the model picker always exists")?
        .state
        .options
        .len();
    assert_eq!(models, 2, "the model list keeps one row per model");

    state.picker.open(ActivePicker::Model);
    confirm_model(&mut state, "openai/gpt-5.4")?;

    // -- Exec
    for ch in "hig".chars() {
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Char(ch)), None);
    }

    // -- Check
    assert_eq!(
        level_row_ids(&state)?.len(),
        4,
        "the popup keeps its rows; the query narrows the view only"
    );
    let filtered = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .filtered();
    assert_eq!(filtered.len(), 1, "only the high level survives the query");
    assert_eq!(filtered[0].display, "high");
    Ok(())
}

/// The level popup submits a switch action shaped like the model picker's:
/// the identity flows through the same seam.
#[test]
fn test_picker_level_confirm_resolves_the_switch_action() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.set_picker_options(
        ActivePicker::Model,
        vec![levelled_model("gpt-5.4", &["none"])],
    );
    state.picker.open(ActivePicker::Model);
    confirm_model(&mut state, "openai/gpt-5.4")?;
    state.picker.position_selection("openai/gpt-5.4#none");

    // -- Exec
    let outcome = state.picker.handle_key(
        crate::interaction::input::Key::Enter,
        &ActiveModel {
            model: "openai/gpt-5.4".to_string(),
            level: Some("none".to_string()),
        },
    );

    // -- Check
    assert!(
        matches!(
            outcome,
            PickerKeyOutcome::Submit(SubmitAction::Switch(SwitchRequest::Model(identity)))
                if identity == "openai/gpt-5.4#none"
        ),
        "the popup resolves the same switch action the model list does"
    );
    Ok(())
}

// endregion: --- Query and dispatch seam

// region:    --- Active identity

/// Opening the model picker with a levelled active model positions the
/// selection on that model's row, which is bare.
#[test]
fn test_picker_opens_on_the_active_model_when_the_identity_carries_a_level() -> Result<()> {
    // -- Setup & Fixtures: the active model runs at `high`.
    let mut state = AppState::default();
    state.status.identity.active_model = ActiveModel {
        model: "openai/gpt-5.5".to_string(),
        level: Some("high".to_string()),
    };
    state.set_picker_options(
        ActivePicker::Model,
        vec![
            levelled_model("gpt-5.4", &["none"]),
            levelled_model("gpt-5.5", &["low", "high"]),
        ],
    );

    // -- Exec
    let opened = state.execute_shared_ui_action(SharedUiAction::Models);

    // -- Check
    assert!(opened);
    let model_state = state
        .picker
        .active_state()
        .ok_or("the model picker should be open")?;
    assert_eq!(
        model_state
            .options
            .get(model_state.selection)
            .map(|row| row.id.as_str()),
        Some("openai/gpt-5.5"),
        "the list positions on the active model, not its level"
    );
    Ok(())
}

// endregion: --- Active identity

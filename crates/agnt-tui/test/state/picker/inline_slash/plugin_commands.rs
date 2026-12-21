use super::*;

use crate::interaction::input::Key;

/// WHEN the folded plugin rows declare commands, THE inline list SHALL offer
/// them beside the host rows under the one match rule, SHALL put `/name ` in the
/// input when one is accepted, and SHALL close once the text passes the command
/// token.
#[test]
fn test_state_picker_inline_slash_lists_plugin_commands() -> Result<()> {
    // -- Setup & Fixtures: one loaded plugin declaring `/team`.
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(crate::test_support::plugin_loaded(
            "greeter",
            &[("team", crate::test_support::TEAM_DESCRIPTION)],
        ));

    // -- Exec: the `/te` query keeps the host theme row and the plugin row.
    state.check_inline_slash("/te");

    // -- Check: the host rows come first, the plugin row after them.
    assert_eq!(inline_slash_ids(&state)?, vec!["/theme", "/team"]);
    assert_eq!(
        state.picker.selected_plugin_command_refill(),
        None,
        "the host row is selected, so its accept stays the submit lane"
    );

    // -- Exec: one step down selects the plugin row, and the accept does not
    // submit it.
    let outcome = state.picker.handle_key(Key::Down, &Default::default());
    assert!(
        matches!(outcome, PickerKeyOutcome::Consumed(true)),
        "a move consumes the key"
    );
    let outcome = state.picker.handle_key(Key::Enter, &Default::default());

    // -- Check: the row claims no submit; the surface refills the input instead.
    assert!(
        matches!(outcome, PickerKeyOutcome::Consumed(true)),
        "a plugin row's accept belongs to the surface, not the submit lane"
    );
    assert_eq!(
        state.picker.selected_plugin_command_refill().as_deref(),
        Some("/team "),
        "the accept fills the label and the space that ends the token"
    );

    // -- Exec & Check: the refill reads the payload, not the display.
    let picker = state.picker.active_state_mut().ok_or("picker is open")?;
    let row = picker.options.get_mut(picker.selection).ok_or("row")?;
    row.display = "team — greeter".to_string();
    let refill = state.picker.selected_plugin_command_refill();
    assert_eq!(refill.as_deref(), Some("/team "), "the payload's name");

    // -- Exec: the text moves past the command token.
    state.check_inline_slash("/team foo bar baz");

    // -- Check: no label holds those letters in order, so the list closes.
    assert_eq!(state.picker.render_kind(), None);
    Ok(())
}

/// WHEN the inline list offers a plugin command, THE row's payload SHALL carry
/// the description the fact published, while the row's id, display and search
/// text stay the `/name` label the surface writes back.
#[test]
fn test_state_picker_inline_slash_plugin_row_carries_its_description() -> Result<()> {
    // -- Setup & Fixtures: one loaded plugin declaring `/weather`.
    let description = "Report the current weather for one city.";
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(crate::test_support::plugin_loaded(
            "weather",
            &[("weather", description)],
        ));

    // -- Exec
    state.check_inline_slash("/we");

    // -- Check: the label is the command, the payload carries the hint.
    let picker = state.picker.active_state().ok_or("picker is open")?;
    let row = picker.options.get(picker.selection).ok_or("row")?;
    assert_eq!(
        row.id, "/weather",
        "the id is the label the surface writes back"
    );
    assert_eq!(row.display, "/weather", "the display is the label alone");
    assert_eq!(row.search_text, "/weather", "the search text is the label");
    match &row.payload {
        PickerPayload::PluginCommand { name, description } => {
            assert_eq!(name, "weather");
            assert_eq!(description, "Report the current weather for one city.");
        }
        other => return Err(format!("the plugin row's payload is {}", other.kind_name()).into()),
    }
    Ok(())
}

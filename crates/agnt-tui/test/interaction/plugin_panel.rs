//! The plugin panel's keys and its entry points.

use super::*;
use agnt_kernel::PluginCapability;
use agnt_runtime::bus::{FactRecord, SharedUiAction};

/// WHEN `/plugins` arrives as the shared action, THE surface SHALL open the
/// plugin panel; the command palette's Plugins row SHALL name the same panel.
#[test]
fn plugins_action_and_palette_row_open_the_same_panel() {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    let changed = state.execute_shared_ui_action(SharedUiAction::Plugins);

    // -- Check: the action opens the panel, and the palette row names it.
    assert!(changed);
    assert_eq!(state.info_panel, Some(InfoPanel::Plugins));
    assert_eq!(
        crate::state::CommandPaletteAction::Plugins.info_panel(),
        Some(InfoPanel::Plugins)
    );

    // -- Exec & Check: Esc closes it.
    let changed = dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Esc), None);
    assert!(changed);
    assert_eq!(state.info_panel, None);
}

/// Type-to-filter through the real dispatcher: printable characters build the
/// query and re-filter, Space filters like any other character (the panel has no
/// action), Backspace erases, and Esc closes while discarding the query.
#[test]
fn plugins_panel_type_to_filter_through_the_dispatcher() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = three_plugin_state();

    // -- Exec: type "c7".
    for ch in "c7".chars() {
        let changed =
            dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Char(ch)), None);
        assert!(changed, "typing must repaint: {ch}");
    }

    // -- Check: the query is held and the rows narrowed to the subsequence match.
    assert_eq!(state.status.plugin.query(), "c7");
    let names = state
        .status
        .plugin
        .plugins_filtered()
        .iter()
        .map(|plugin| plugin.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["context7-notes"]);
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec: Space filters, because the read-only panel has no action key.
    dispatch_terminal_event(
        &mut state,
        &TerminalEvent::Key(TerminalKey::Char(' ')),
        None,
    );

    // -- Check: the space joined the query and nothing was toggled.
    assert_eq!(state.status.plugin.query(), "c7 ");
    assert!(
        state.status.plugin.plugins_filtered().is_empty(),
        "the space narrows the view to nothing"
    );

    // -- Exec & Check: Backspace erases the last query character.
    dispatch_terminal_event(
        &mut state,
        &TerminalEvent::Key(TerminalKey::Backspace),
        None,
    );
    assert_eq!(state.status.plugin.query(), "c7");

    // -- Exec & Check: Esc closes the panel and discards the query.
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Esc), None);
    assert_eq!(state.info_panel, None);
    assert_eq!(state.status.plugin.query(), "");
    Ok(())
}

/// The plugin panel's moves walk the filtered rows: arrows step one row and
/// wrap, page keys step a page and clamp, and the details follow the selection.
#[test]
fn plugins_panel_moves_walk_the_filtered_rows() -> Result<()> {
    // -- Setup & Fixtures: four plugins.
    let mut state = AppState::default();
    for name in ["alpha", "beta", "gamma", "delta"] {
        state
            .status
            .reduce_fact_record(loaded(name, "0.1.0", &["greet"]));
    }
    state.open_info_panel(InfoPanel::Plugins);

    // -- Exec & Check: one Down steps one row, and the details follow it.
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Down), None);
    assert_eq!(state.status.plugin.selection, 1);
    let selected = state
        .status
        .plugin
        .selected_plugin()
        .ok_or("should select a plugin")?;
    assert_eq!(selected.name, "beta");

    // -- Exec & Check: Up off the top row wraps onto the last row.
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Up), None);
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Up), None);
    assert_eq!(state.status.plugin.selection, 3);

    // -- Exec & Check: a page up clamps on the first row and a page down on the
    // last.
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::PageUp), None);
    assert_eq!(state.status.plugin.selection, 0);
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::PageDown), None);
    assert_eq!(state.status.plugin.selection, 3);

    // -- Exec & Check: with a query active the moves walk the filtered rows.
    for ch in "ta".chars() {
        dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Char(ch)), None);
    }
    let names = state
        .status
        .plugin
        .plugins_filtered()
        .iter()
        .map(|plugin| plugin.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["beta", "delta"]);
    assert_eq!(state.status.plugin.selection, 0);
    let selected = state
        .status
        .plugin
        .selected_plugin()
        .ok_or("should select a plugin")?;
    assert_eq!(selected.name, "beta");
    dispatch_terminal_event(&mut state, &TerminalEvent::Key(TerminalKey::Down), None);
    let selected = state
        .status
        .plugin
        .selected_plugin()
        .ok_or("should select a plugin")?;
    assert_eq!(selected.name, "delta");
    Ok(())
}

// region:    --- Test Support

/// An open plugin panel holding three plugins.
fn three_plugin_state() -> AppState {
    let mut state = AppState::default();
    for name in ["c5t-bridge", "context7-notes", "github-sync"] {
        state.status.reduce_fact_record(loaded(name, "0.1.0", &[]));
    }
    state.open_info_panel(InfoPanel::Plugins);
    state
}

/// A loaded-plugin fact for the fixtures.
fn loaded(name: &str, version: &str, tools: &[&str]) -> FactRecord {
    FactRecord::PluginLoaded {
        name: name.to_string(),
        version: version.to_string(),
        capabilities: vec![PluginCapability::OnPrompt],
        tools: tools.iter().map(|tool| tool.to_string()).collect(),
        commands: Vec::new(),
    }
}

// endregion: --- Test Support

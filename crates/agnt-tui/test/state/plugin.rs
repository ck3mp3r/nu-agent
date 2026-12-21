use crate::state::*;
use agnt_kernel::{PluginCapability, PluginCommandSummary};

use agnt_runtime::bus::FactRecord;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the plugin facts are reduced, THE `PluginState` SHALL hold every plugin
/// in declaration order with its own fields.
#[test]
fn plugin_facts_fold_into_the_list_in_declaration_order() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    let loaded_greeter = state.status.reduce_fact_record(loaded(
        "greeter",
        "0.1.0",
        vec![PluginCapability::OnPrompt],
        &["greet", "add"],
        &[("team", crate::test_support::TEAM_DESCRIPTION)],
    ));
    let skipped_broken = state
        .status
        .reduce_fact_record(skipped("broken", "manifest version is not semver"));
    let loaded_clock = state.status.reduce_fact_record(loaded(
        "clock",
        "0.2.0",
        vec![PluginCapability::OnTurnStarted],
        &[],
        &[],
    ));

    // -- Check: every fact repaints, and the rows keep the order the host
    // reported them in.
    assert!(loaded_greeter && skipped_broken && loaded_clock);
    let names = state
        .status
        .plugin
        .plugins
        .iter()
        .map(|plugin| plugin.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["greeter", "broken", "clock"]);

    let greeter = row(&state, "greeter")?;
    assert_eq!(greeter.state, PluginRowState::Loaded);
    assert_eq!(greeter.version, "0.1.0");
    assert_eq!(greeter.capabilities, vec![PluginCapability::OnPrompt]);
    assert_eq!(greeter.tools, vec!["greet".to_string(), "add".to_string()]);
    assert_eq!(command_names(&state, "greeter")?, vec!["team"]);
    assert_eq!(greeter.error, None);

    let broken = row(&state, "broken")?;
    assert_eq!(broken.state, PluginRowState::Skipped);
    assert_eq!(
        broken.error.as_deref(),
        Some("manifest version is not semver")
    );
    assert!(broken.commands.is_empty());

    let clock = row(&state, "clock")?;
    assert_eq!(clock.state, PluginRowState::Loaded);
    assert_eq!(clock.tools, Vec::<String>::new());
    assert_eq!(clock.commands, Vec::<PluginCommandSummary>::new());
    Ok(())
}

/// A fact for a plugin the list already holds replaces that row in place, and a
/// skip retires what the earlier load declared.
#[test]
fn plugin_fact_upserts_the_row_it_already_owns() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.reduce_fact_record(loaded(
        "greeter",
        "0.1.0",
        vec![PluginCapability::OnPrompt],
        &["greet"],
        &[],
    ));
    state.status.reduce_fact_record(loaded(
        "clock",
        "0.2.0",
        vec![PluginCapability::OnTurnStarted],
        &[],
        &[],
    ));

    // -- Exec: the host reports the greeter again, with more than it declared
    // the first time.
    state.status.reduce_fact_record(loaded(
        "greeter",
        "0.3.0",
        vec![PluginCapability::OnAgentStopped, PluginCapability::OnPrompt],
        &["greet", "add"],
        &[("team", crate::test_support::TEAM_DESCRIPTION)],
    ));

    // -- Check: one row per plugin, and the later fact wins.
    assert_eq!(state.status.plugin.plugins.len(), 2);
    let greeter = row(&state, "greeter")?;
    assert_eq!(greeter.version, "0.3.0");
    assert_eq!(
        greeter.capabilities,
        vec![PluginCapability::OnAgentStopped, PluginCapability::OnPrompt]
    );
    assert_eq!(greeter.tools, vec!["greet".to_string(), "add".to_string()]);

    // -- Exec: the same plugin is then reported as skipped.
    state
        .status
        .reduce_fact_record(skipped("greeter", "handshake failed"));

    // -- Check: the row keeps its position and drops what a running plugin
    // declares.
    assert_eq!(state.status.plugin.plugins.len(), 2);
    let greeter = row(&state, "greeter")?;
    assert_eq!(greeter.state, PluginRowState::Skipped);
    assert_eq!(greeter.error.as_deref(), Some("handshake failed"));
    assert!(greeter.capabilities.is_empty());
    assert!(greeter.tools.is_empty());
    assert!(greeter.commands.is_empty());
    assert_eq!(
        state
            .status
            .plugin
            .plugins
            .first()
            .map(|plugin| plugin.name.as_str()),
        Some("greeter")
    );
    Ok(())
}

/// The query narrows the rows the selection runs over, and the invariant sweep
/// holds the selection inside them.
#[test]
fn plugin_panel_query_narrows_the_rows_the_clamp_holds_to() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    for name in ["c5t-bridge", "context7-notes", "github-sync"] {
        state.status.reduce_fact_record(loaded(
            name,
            "0.1.0",
            vec![PluginCapability::OnPrompt],
            &[],
            &[],
        ));
    }

    // -- Exec & Check: an empty query keeps every row, so the clamp holds the
    // selection to the last of the three.
    state.status.plugin.selection = 9;
    state.status.plugin.clamp_selection();
    assert_eq!(state.status.plugin.selection, 2);

    // -- Exec & Check: a case-insensitive subsequence query narrows the view to
    // one row, and the clamp follows it.
    state.status.plugin.query = "C7".to_string();
    state.status.plugin.selection = 2;
    state.status.plugin.clamp_selection();
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec & Check: a query nothing matches leaves the selection at the top.
    state.status.plugin.query = "zzz".to_string();
    state.status.plugin.selection = 1;
    state.status.plugin.clamp_selection();
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec: the invariant sweep is the caller production has, so a stale
    // selection is repaired there too.
    state.status.plugin.query = "C7".to_string();
    state.status.plugin.selection = 2;
    state.ensure_invariants();

    // -- Check
    assert_eq!(state.status.plugin.selection, 0);
    Ok(())
}

/// WHEN the panel query is edited, THE `PluginState` SHALL narrow the rendered
/// rows and SHALL re-filter from the top row.
#[test]
fn plugin_panel_query_edits_narrow_the_rendered_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    for name in ["c5t-bridge", "context7-notes", "github-sync"] {
        state.status.reduce_fact_record(loaded(
            name,
            "0.1.0",
            vec![PluginCapability::OnPrompt],
            &[],
            &[],
        ));
    }
    assert_eq!(state.status.plugin.query(), "");
    assert_eq!(state.status.plugin.plugins_filtered().len(), 3);

    // -- Exec: a character narrows the view to the one matching row.
    for ch in "ct7".chars() {
        state.status.plugin.append_plugin_panel_query_char(ch);
    }

    // -- Check
    assert_eq!(state.status.plugin.query(), "ct7");
    let names = state
        .status
        .plugin
        .plugins_filtered()
        .iter()
        .map(|plugin| plugin.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["context7-notes"]);
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec: a backspace widens the view again and re-filters from the top.
    state.status.plugin.selection = 1;
    assert!(state.status.plugin.backspace_plugin_panel_query_char());

    // -- Check
    assert_eq!(state.status.plugin.query(), "ct");
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec & Check: an emptied query shows every row, and clearing an empty
    // query reports nothing changed.
    state.status.plugin.clear_plugin_panel_query();
    assert_eq!(state.status.plugin.plugins_filtered().len(), 3);
    assert!(!state.status.plugin.backspace_plugin_panel_query_char());
    Ok(())
}

/// WHEN the plugin panel receives movement keys, THE `PluginState` SHALL move
/// the filtered selection, wrapping on up/down and clamping on page moves.
#[test]
fn plugin_panel_moves_and_pages_over_the_filtered_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    for name in ["greeter", "clock", "sync"] {
        state.status.reduce_fact_record(loaded(
            name,
            "0.1.0",
            vec![PluginCapability::OnPrompt],
            &[],
            &[],
        ));
    }

    // -- Exec & Check: down advances, and down off the last row wraps to the top.
    state.status.plugin.plugin_panel_move_down();
    assert_eq!(state.status.plugin.selection, 1);
    state.status.plugin.plugin_panel_move_down();
    state.status.plugin.plugin_panel_move_down();
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec & Check: up off the first row wraps to the last.
    state.status.plugin.plugin_panel_move_up();
    assert_eq!(state.status.plugin.selection, 2);
    state.status.plugin.plugin_panel_move_up();
    assert_eq!(state.status.plugin.selection, 1);

    // -- Exec & Check: a page down stops on the last row, a page up on the first.
    state.status.plugin.plugin_panel_page_down();
    assert_eq!(state.status.plugin.selection, 2);
    state.status.plugin.plugin_panel_page_up();
    assert_eq!(state.status.plugin.selection, 0);

    // -- Exec & Check: a view with no rows keeps the selection at the top.
    state.status.plugin.append_plugin_panel_query_char('z');
    state.status.plugin.plugin_panel_move_down();
    assert_eq!(state.status.plugin.selection, 0);
    assert!(state.status.plugin.selected_plugin().is_none());
    Ok(())
}

/// The selected row the panel acts on is the selected row of the *filtered*
/// view, so a query moves the details onto the row the reader sees.
#[test]
fn plugin_panel_selection_names_the_filtered_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.reduce_fact_record(loaded(
        "c5t-bridge",
        "0.1.0",
        vec![PluginCapability::OnPrompt],
        &["query"],
        &[],
    ));
    state
        .status
        .reduce_fact_record(skipped("github-sync", "handshake failed"));

    // -- Exec & Check: without a query the top row is the first in declaration
    // order.
    assert_eq!(selected_name(&state), Some("c5t-bridge"));

    // -- Exec: filter down to the second row.
    for ch in "sync".chars() {
        state.status.plugin.append_plugin_panel_query_char(ch);
    }

    // -- Check: the selection follows the filtered view, not the full list.
    assert_eq!(selected_name(&state), Some("github-sync"));
    let selected = state
        .status
        .plugin
        .selected_plugin()
        .ok_or("should select a plugin")?;
    assert_eq!(selected.state, PluginRowState::Skipped);
    assert_eq!(selected.error.as_deref(), Some("handshake failed"));
    Ok(())
}

/// WHEN the panel seeded a `loading` row per declared plugin, THEN each row
/// SHALL resolve from the live fact, and no row SHALL still be loading once the
/// load has resolved every plugin it declared.
#[test]
fn plugin_pending_rows_resolve_with_the_live_facts() -> Result<()> {
    // -- Setup & Fixtures: the session's directory declares two plugins, and the
    // load has not landed yet.
    let mut state = AppState::default();
    state
        .status
        .plugin
        .set_plugin_pending(vec!["greeter".to_string(), "broken".to_string()]);

    // -- Exec: each plugin's outcome arrives on the bus.
    state.status.reduce_fact_record(loaded(
        "greeter",
        "0.1.0",
        vec![PluginCapability::OnPrompt],
        &["greet"],
        &[],
    ));
    state
        .status
        .reduce_fact_record(skipped("broken", "manifest version is not semver"));

    // -- Check
    let rows = &state.status.plugin.plugins;
    let names = rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>();
    assert_eq!(
        names,
        vec!["greeter", "broken"],
        "no row is added or dropped"
    );
    let greeter = row(&state, "greeter")?;
    assert_eq!(greeter.state, PluginRowState::Loaded);
    assert_eq!(greeter.version, "0.1.0");
    let broken = row(&state, "broken")?;
    assert_eq!(broken.state, PluginRowState::Skipped);
    assert_eq!(
        broken.error.as_deref(),
        Some("manifest version is not semver")
    );
    assert!(
        rows.iter().all(|row| row.state != PluginRowState::Loading),
        "no row shows loading once every declared plugin resolved: {rows:?}"
    );
    Ok(())
}

/// WHEN a declared plugin resolves under a name other than the directory's,
/// THEN the loading row SHALL retire with the load: nothing is loading once as
/// many plugins resolved as the directory declared.
#[test]
fn plugin_loading_row_retires_when_the_declared_count_resolves() -> Result<()> {
    // -- Setup & Fixtures: one declared plugin, named by its directory.
    let mut state = AppState::default();
    state
        .status
        .plugin
        .set_plugin_pending(vec!["greeter-dir".to_string()]);

    // -- Exec: its manifest names it otherwise, and the fact carries that name.
    state
        .status
        .reduce_fact_record(loaded("greeter", "0.1.0", vec![], &["greet"], &[]));

    // -- Check
    let names = state
        .status
        .plugin
        .plugins
        .iter()
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        vec!["greeter"],
        "the loading row must retire once the declared plugin resolved"
    );
    Ok(())
}

// region:    --- Test Support

/// A loaded-plugin fact for the fixtures: each command is a name and the
/// description beside it.
fn loaded(
    name: &str,
    version: &str,
    capabilities: Vec<PluginCapability>,
    tools: &[&str],
    commands: &[(&str, &str)],
) -> FactRecord {
    FactRecord::PluginLoaded {
        name: name.to_string(),
        version: version.to_string(),
        capabilities,
        tools: tools.iter().map(|tool| tool.to_string()).collect(),
        commands: commands
            .iter()
            .map(|(name, description)| PluginCommandSummary {
                name: name.to_string(),
                description: description.to_string(),
            })
            .collect(),
    }
}

/// A skipped-plugin fact for the fixtures.
fn skipped(name: &str, error: &str) -> FactRecord {
    FactRecord::PluginSkipped {
        name: name.to_string(),
        error: error.to_string(),
    }
}

/// The name the filtered view selects, or `None` when it holds no row.
fn selected_name(state: &AppState) -> Option<&str> {
    state
        .status
        .plugin
        .selected_plugin()
        .map(|plugin| plugin.name.as_str())
}

/// The command names the row `name` declares, in declaration order.
fn command_names<'a>(state: &'a AppState, name: &str) -> Result<Vec<&'a str>> {
    Ok(row(state, name)?
        .commands
        .iter()
        .map(|command| command.name.as_str())
        .collect())
}

/// The row the list holds for `name`.
fn row<'a>(state: &'a AppState, name: &str) -> Result<&'a PluginEntry> {
    state
        .status
        .plugin
        .plugins
        .iter()
        .find(|plugin| plugin.name == name)
        .ok_or_else(|| format!("should hold a row for {name}").into())
}

// endregion: --- Test Support

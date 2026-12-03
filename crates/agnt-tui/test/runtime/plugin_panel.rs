//! Plugin panel test suite: the table model, the title, and the details pane.

use super::*;
use agnt_kernel::{PluginCapability, PluginCommandSummary};
use agnt_runtime::bus::FactRecord;

/// WHEN the panel renders the plugin list, THE table SHALL show each plugin's
/// name, version and loaded/skipped state, and SHALL mark a skipped row.
#[test]
fn plugins_table_model_lists_name_version_and_state() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.reduce_fact_record(FactRecord::PluginLoaded {
        name: "greeter".to_string(),
        version: "0.1.0".to_string(),
        capabilities: vec![PluginCapability::OnAgentStopped, PluginCapability::OnPrompt],
        tools: vec!["greet".to_string(), "add".to_string()],
        commands: summaries(&["team", "roster"]),
    });
    state.status.reduce_fact_record(FactRecord::PluginSkipped {
        name: "broken".to_string(),
        error: "manifest version is not semver".to_string(),
    });

    // -- Exec
    let model = plugins_table_model_for_test(&state, 80, 10);

    // -- Check
    assert_eq!(model.columns, vec!["Name", "Version", "State"]);
    assert_eq!(model.controls_line, plugins_panel_controls_line());
    assert_eq!(
        model.rows[0].0,
        [
            "greeter".to_string(),
            "0.1.0".to_string(),
            "loaded".to_string()
        ]
    );
    assert!(!model.rows[0].1);

    // -- Check: the skipped row carries no declaration and is marked skipped.
    assert_eq!(
        model.rows[1].0,
        ["broken".to_string(), "—".to_string(), "skipped".to_string()]
    );
    assert!(model.rows[1].1);
    Ok(())
}

/// A typed query narrows the table rows and replaces the controls line with the
/// palette-style query line; the selection re-bases onto the filtered rows.
#[test]
fn plugins_table_model_filters_rows_by_query() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    for name in ["c5t-bridge", "context7-notes", "github-sync"] {
        state.status.reduce_fact_record(FactRecord::PluginLoaded {
            name: name.to_string(),
            version: "0.1.0".to_string(),
            capabilities: vec![PluginCapability::OnPrompt],
            tools: Vec::new(),
            commands: Vec::new(),
        });
    }

    // -- Exec: a subsequence query.
    for ch in "ct7".chars() {
        state.status.plugin.append_plugin_panel_query_char(ch);
    }

    // -- Check: only the match renders, under the query line, still selected.
    let model = plugins_table_model_for_test(&state, 80, 10);
    assert_eq!(model.controls_line, "Query: ct7");
    let names = model
        .rows
        .iter()
        .map(|row| row.0[0].as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["context7-notes"]);
    assert_eq!(model.selected, Some(0));
    assert_eq!(model.overflow_cue, None);

    // -- Exec: a query matching nothing.
    state.status.plugin.append_plugin_panel_query_char('z');

    // -- Check: an empty table keeps its columns and drops the selection.
    let model = plugins_table_model_for_test(&state, 80, 10);
    assert!(model.rows.is_empty());
    assert_eq!(model.selected, None);
    Ok(())
}

/// The table model locks the exact overflow cue and selected mapping for the
/// top, middle, and bottom windows.
#[test]
fn plugins_table_model_overflow_windows() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&str, usize, usize, &str, &str); 3] = [
        (
            "top",
            0,
            0,
            "plug-0",
            "↑/↓ select · type to filter · Esc close · 1-5 / 8",
        ),
        (
            "middle",
            5,
            4,
            "plug-5",
            "↑/↓ select · type to filter · Esc close · 2-6 / 8",
        ),
        (
            "bottom",
            7,
            4,
            "plug-7",
            "↑/↓ select · type to filter · Esc close · 4-8 / 8",
        ),
    ];

    // -- Exec & Check
    for (label, selection, expected_selected, expected_name, expected_cue) in cases {
        let mut state = AppState::default();
        for idx in 0..8 {
            state.status.reduce_fact_record(FactRecord::PluginLoaded {
                name: format!("plug-{idx}"),
                version: "0.1.0".to_string(),
                capabilities: vec![PluginCapability::OnPrompt],
                tools: Vec::new(),
                commands: Vec::new(),
            });
        }
        state.status.plugin.selection = selection;

        let model = plugins_table_model_for_test(&state, 80, 7);
        assert_eq!(model.selected, Some(expected_selected), "{label}");
        let selected = model.selected.ok_or("should have selection")?;
        assert_eq!(model.rows[selected].0[0], expected_name, "{label}");
        assert_eq!(model.overflow_cue.as_deref(), Some(expected_cue), "{label}");
    }
    Ok(())
}

/// The plugin panel title is the bare label without a cue, and carries the
/// overflow cue inside parentheses when one is offered.
#[test]
fn plugins_panel_title_is_the_bare_label_without_a_cue() -> Result<()> {
    // -- Setup & Fixtures & Exec & Check
    assert_eq!(plugins_panel_title(None, 56), "Plugins");
    assert_eq!(
        plugins_panel_title(Some("1-5 / 8"), 72),
        "Plugins (1-5 / 8)"
    );
    Ok(())
}

/// THE details pane SHALL name the selected plugin, and SHALL render a skipped
/// plugin with the error that stopped it.
#[test]
fn plugins_selected_details_name_the_plugin_and_its_disposition() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.reduce_fact_record(FactRecord::PluginLoaded {
        name: "greeter".to_string(),
        version: "0.1.0".to_string(),
        capabilities: vec![PluginCapability::OnAgentStopped, PluginCapability::OnPrompt],
        tools: vec!["greet".to_string(), "add".to_string()],
        commands: summaries(&["team", "roster"]),
    });
    state.status.reduce_fact_record(FactRecord::PluginSkipped {
        name: "broken".to_string(),
        error: "manifest version is not semver".to_string(),
    });

    // -- Exec & Check: the loaded plugin's details.
    let loaded = plugins_selected_details_lines_for_test(&state);
    assert_eq!(
        loaded,
        vec![
            "Plugin: greeter (loaded)",
            "Version: 0.1.0",
            "Capabilities: on_agent_stopped, on_prompt",
            "Tools: greet, add",
            "Commands: team, roster",
        ]
    );

    // -- Exec & Check: the skipped plugin's details carry the reason.
    state.status.plugin.plugin_panel_move_down();
    let skipped = plugins_selected_details_lines_for_test(&state);
    assert_eq!(
        skipped,
        vec![
            "Plugin: broken (skipped)",
            "Error: manifest version is not semver",
        ]
    );
    Ok(())
}

/// WHEN the plugin panel opens, THE frame SHALL paint the table headers, each
/// plugin's row, and the details of the selected plugin.
#[tokio::test]
async fn plugins_panel_renders_the_list_and_the_selected_details() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    let state = &mut driver.coordinator_mut().state;
    state.status.reduce_fact_record(FactRecord::PluginLoaded {
        name: "greeter".to_string(),
        version: "0.1.0".to_string(),
        capabilities: vec![PluginCapability::OnPrompt],
        tools: vec!["greet".to_string()],
        commands: summaries(&["team"]),
    });
    state.status.reduce_fact_record(FactRecord::PluginSkipped {
        name: "broken".to_string(),
        error: "handshake failed".to_string(),
    });
    state.open_info_panel(crate::state::InfoPanel::Plugins);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: the columns, both rows, and the selected plugin's details paint.
    let text = driver.buffer_text();
    for needle in [
        "Name",
        "Version",
        "State",
        "greeter",
        "0.1.0",
        "broken",
        "team",
        "Plugin: greeter (loaded)",
    ] {
        assert!(
            text.contains(needle),
            "the frame must paint {needle:?}: {text}"
        );
    }

    // -- Exec: move onto the skipped row.
    driver.advance_with_frame(&[key(TerminalKey::Down)]).await?;

    // -- Check: the details carry the error that stopped it.
    let text = driver.buffer_text();
    assert!(
        text.contains("Plugin: broken (skipped)"),
        "the details follow the selection: {text}"
    );
    assert!(
        text.contains("Error: handshake failed"),
        "a skipped plugin's reason paints: {text}"
    );
    Ok(())
}

/// The painted rows are the details stack wrapped to the pane and cut to its
/// height: a zero-row pane paints nothing, and a short pane keeps the head.
#[test]
fn plugins_painted_details_fit_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.reduce_fact_record(FactRecord::PluginLoaded {
        name: "greeter".to_string(),
        version: "0.1.0".to_string(),
        capabilities: vec![PluginCapability::OnPrompt],
        tools: vec!["greet".to_string(), "add".to_string()],
        commands: Vec::new(),
    });

    // -- Exec & Check: no rows for a pane with no height.
    let zero = plugins_painted_details_rows_for_test(&state, 0, 80);
    assert!(zero.is_empty());

    // -- Exec & Check: a one-row pane keeps the identity line.
    let one = plugins_painted_details_rows_for_test(&state, 1, 80);
    assert_eq!(one, vec!["Plugin: greeter (loaded)"]);

    // -- Exec & Check: two rows keep the head of the stack.
    let two = plugins_painted_details_rows_for_test(&state, 2, 80);
    assert_eq!(two, vec!["Plugin: greeter (loaded)", "Version: 0.1.0"]);

    // -- Exec & Check: a narrow pane wraps a long row instead of clipping it.
    let narrow = plugins_painted_details_rows_for_test(&state, 8, 16);
    assert!(
        narrow.len() > 4,
        "the narrow pane must wrap the stack, not clip it: {narrow:?}"
    );
    assert_eq!(narrow.first().map(String::as_str), Some("Plugin: greeter"));

    // -- Exec & Check: the height cap trims the wrapped rows head-first.
    let capped = plugins_painted_details_rows_for_test(&state, 3, 16);
    assert_eq!(capped.len(), 3);
    Ok(())
}

/// WHEN the coordinator seeds the panel rows from the runtime's plugin
/// summary, THE panel state SHALL hold each loaded row with its declaration
/// and each skipped row with the error that stopped it, in summary order.
#[test]
fn set_plugin_summary_seeds_loaded_and_skipped_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(80, 10, None);
    let summary = vec![
        FactRecord::PluginLoaded {
            name: "greeter".to_string(),
            version: "0.1.0".to_string(),
            capabilities: vec![PluginCapability::OnAgentStopped, PluginCapability::OnPrompt],
            tools: vec!["greet".to_string(), "add".to_string()],
            commands: summaries(&["team"]),
        },
        FactRecord::PluginSkipped {
            name: "broken".to_string(),
            error: "manifest version is not semver".to_string(),
        },
    ];

    // -- Exec
    coordinator.set_plugin_summary(summary);

    // -- Check: the loaded row carries what the manifest declares.
    let rows = &coordinator.state.status.plugin.plugins;
    let names = rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>();
    assert_eq!(names, vec!["greeter", "broken"]);
    assert_eq!(rows[0].version, "0.1.0");
    assert_eq!(
        rows[0].capabilities,
        vec![PluginCapability::OnAgentStopped, PluginCapability::OnPrompt]
    );
    assert_eq!(rows[0].tools, vec!["greet".to_string(), "add".to_string()]);
    assert_eq!(
        rows[0]
            .commands
            .iter()
            .map(|command| command.name.as_str())
            .collect::<Vec<_>>(),
        vec!["team"]
    );
    assert!(rows[0].loaded);
    assert_eq!(rows[0].error, None);

    // -- Check: the skipped row carries the failure and no declaration.
    assert!(!rows[1].loaded);
    assert_eq!(
        rows[1].error.as_deref(),
        Some("manifest version is not semver")
    );
    assert_eq!(rows[1].version, "");
    assert!(rows[1].tools.is_empty());
    assert!(rows[1].commands.is_empty());
    Ok(())
}

/// WHEN the runtime's plugin summary is empty, THE panel state plugin rows
/// SHALL stay empty.
#[test]
fn set_plugin_summary_of_empty_summary_leaves_rows_empty() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(80, 10, None);

    // -- Exec
    coordinator.set_plugin_summary(Vec::new());

    // -- Check
    assert!(coordinator.state.status.plugin.plugins.is_empty());
    Ok(())
}

/// The command summaries a loaded-plugin fact carries for `names`: the panel
/// prints the names alone, so the description is content the row does not use.
fn summaries(names: &[&str]) -> Vec<PluginCommandSummary> {
    names
        .iter()
        .map(|name| PluginCommandSummary {
            name: name.to_string(),
            description: format!("Run {name}."),
        })
        .collect()
}

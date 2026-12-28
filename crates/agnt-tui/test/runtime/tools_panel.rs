//! Tools panel test suite: the table model, the filter lens, and the paint.

use super::*;

use crate::state::InfoPanel;
use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_render::catalog::panel::TOOLS_EMPTY_STATE;
use agnt_runtime::bus::FactRecord;

/// WHEN the Tools modal builds its table, THE model SHALL draw the header and
/// one row per tool: its name, the word the kernel action maps to, and the word
/// the visibility flag maps to.
#[test]
fn test_tools_panel_table_model_draws_rows_with_derived_words() -> Result<()> {
    // -- Setup & Fixtures
    let state = tools_state();

    // -- Exec
    let model = tools_table_model_for_test(&state, 80, 10);

    // -- Check: the allow/shown, ask/shown, and deny/hidden rows each read their
    // own derived word.
    assert_eq!(model.columns, vec!["Tool", "Permission", "Visible"]);
    assert_eq!(model.controls_line, tools_panel_controls_line());
    assert_eq!(
        model.rows,
        vec![
            ["read".to_string(), "allow".to_string(), "shown".to_string()],
            ["bash".to_string(), "ask".to_string(), "shown".to_string()],
            [
                "write".to_string(),
                "deny".to_string(),
                "hidden".to_string()
            ],
        ]
    );
    assert_eq!(model.selected, Some(0));
    assert_eq!(model.overflow_cue, None);
    Ok(())
}

/// WHEN a character arrives while the Tools modal is open, THE lens SHALL append
/// it to the filter and refilter; Backspace SHALL drop the last character; Esc
/// SHALL clear the filter and close the modal.
#[test]
fn test_tools_panel_lens_filters_backspaces_and_esc_clears_then_closes() -> Result<()> {
    // -- Setup & Fixtures: the open cycle drops the earlier rows, then the fresh
    // fact fills them.
    let mut state = tools_state();
    state.open_info_panel(InfoPanel::Tools);
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions { rows: tools_rows() });

    // -- Exec: type "wr".
    for ch in "wr".chars() {
        let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Char(ch)), None);
        assert!(changed, "typing must repaint: {ch}");
    }

    // -- Check: the query is held and the rows narrowed to the subsequence match.
    assert_eq!(state.status.tools.query(), "wr");
    let names = state
        .status
        .tools
        .rows_filtered()
        .iter()
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["write"]);

    // -- Exec: Space filters, because the read-only modal has no action key.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Char(' ')), None);

    // -- Check: the space joined the query and nothing else happened.
    assert_eq!(state.status.tools.query(), "wr ");
    assert!(state.status.tools.rows_filtered().is_empty());

    // -- Exec & Check: Backspace erases the last query character.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Backspace), None);
    assert_eq!(state.status.tools.query(), "wr");

    // -- Exec & Check: Esc clears the filter and closes the modal.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Esc), None);
    assert_eq!(state.status.tools.query(), "");
    assert_eq!(state.info_panel, None);
    Ok(())
}

/// WHEN the tools table filters to some rows, THE model SHALL show only the
/// matches and clamp the selection into them; WHEN no row matches, the table
/// SHALL carry no row and no selection.
#[test]
fn test_tools_panel_table_model_filters_and_clamps_selection() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = tools_state();

    // -- Exec: a query matching one tool.
    for ch in "rd".chars() {
        state.status.tools.append_query_char(ch);
    }

    // -- Check: the match renders alone under the query line.
    let model = tools_table_model_for_test(&state, 80, 10);
    assert_eq!(model.controls_line, "Query: rd");
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0][0], "read");
    assert_eq!(model.selected, Some(0));

    // -- Exec: a selection past the filtered rows is clamped onto the match.
    state.status.tools.selection = 4;
    state.status.tools.clamp_selection();

    // -- Check
    let model = tools_table_model_for_test(&state, 80, 10);
    assert_eq!(model.selected, Some(0));

    // -- Exec: a query matching nothing.
    state.status.tools.append_query_char('z');

    // -- Check: an empty table keeps its columns and drops the selection.
    let model = tools_table_model_for_test(&state, 80, 10);
    assert!(model.rows.is_empty());
    assert_eq!(model.selected, None);
    Ok(())
}

/// WHEN the matching rows exceed the popup body height, THE model SHALL scroll
/// with the selection and carry the overflow cue for each window.
#[test]
fn test_tools_panel_table_model_overflow_windows() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&str, usize, usize, &str, &str); 3] = [
        (
            "top",
            0,
            0,
            "tool-0",
            "↑/↓ select · type to filter · Esc close · 1-5 / 8",
        ),
        (
            "middle",
            5,
            4,
            "tool-5",
            "↑/↓ select · type to filter · Esc close · 2-6 / 8",
        ),
        (
            "bottom",
            7,
            4,
            "tool-7",
            "↑/↓ select · type to filter · Esc close · 4-8 / 8",
        ),
    ];

    // -- Exec & Check
    for (label, selection, expected_selected, expected_name, expected_cue) in cases {
        let mut state = AppState::default();
        state
            .status
            .reduce_fact_record(FactRecord::ToolPermissions {
                rows: tool_rows_named(8),
            });
        state.status.tools.selection = selection;

        let model = tools_table_model_for_test(&state, 80, 7);
        assert_eq!(model.selected, Some(expected_selected), "{label}");
        let selected = model.selected.ok_or("should have selection")?;
        assert_eq!(model.rows[selected][0], expected_name, "{label}");
        assert_eq!(model.overflow_cue.as_deref(), Some(expected_cue), "{label}");
    }
    Ok(())
}

/// The tools panel's moves walk the filtered rows: arrows step one row and
/// wrap, page keys step a page and clamp.
#[test]
fn test_tools_panel_moves_walk_the_filtered_rows() -> Result<()> {
    // -- Setup & Fixtures: four tools, after the open cycle cleared the panel.
    let mut state = AppState::default();
    state.open_info_panel(InfoPanel::Tools);
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions {
            rows: vec![
                tool_row("alpha", ToolPermissionAction::Allow, true),
                tool_row("beta", ToolPermissionAction::Allow, true),
                tool_row("gamma", ToolPermissionAction::Allow, true),
                tool_row("delta", ToolPermissionAction::Allow, true),
            ],
        });

    // -- Exec & Check: one Down steps one row.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Down), None);
    assert_eq!(state.status.tools.selection, 1);

    // -- Exec & Check: Up off the top row wraps onto the last row.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Up), None);
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Up), None);
    assert_eq!(state.status.tools.selection, 3);

    // -- Exec & Check: a page up clamps on the first row and a page down on the
    // last.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::PageUp), None);
    assert_eq!(state.status.tools.selection, 0);
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::PageDown), None);
    assert_eq!(state.status.tools.selection, 3);

    // -- Exec & Check: with a query active the moves walk the filtered rows.
    for ch in "ta".chars() {
        state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Char(ch)), None);
    }
    let names = state
        .status
        .tools
        .rows_filtered()
        .iter()
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["beta", "delta"]);
    assert_eq!(state.status.tools.selection, 0);
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Down), None);
    assert_eq!(state.status.tools.selection, 1);
    Ok(())
}

/// WHEN the Tools modal paints with rows, THE frame SHALL paint the header and
/// each tool's row; WHEN no row matches the filter, THE modal SHALL paint the
/// empty state instead of the table.
#[tokio::test]
async fn test_tools_panel_render_paints_rows_and_empty_state() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver
        .coordinator_mut()
        .state
        .open_info_panel(InfoPanel::Tools);
    driver
        .coordinator_mut()
        .state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions { rows: tools_rows() });

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: the columns and every row's cells paint.
    let text = driver.buffer_text();
    for needle in [
        "Tool",
        "Permission",
        "Visible",
        "read",
        "allow",
        "bash",
        "ask",
        "write",
        "deny",
        "hidden",
    ] {
        assert!(
            text.contains(needle),
            "the frame must paint {needle:?}: {text}"
        );
    }

    // -- Exec: a query that matches no tool.
    driver
        .coordinator_mut()
        .state
        .status
        .tools
        .append_query_char('z');
    driver.coordinator_mut().mark_render_needed();
    driver.advance_with_frame(&[]).await?;

    // -- Check: the modal paints the empty state.
    let text = driver.buffer_text();
    assert!(
        text.contains(TOOLS_EMPTY_STATE),
        "the empty modal must paint the empty state: {text}"
    );
    Ok(())
}

/// WHEN a fresh open cycle begins, THE ToolsPanelState::clear function SHALL drop
/// the filter with the rows.
#[test]
fn test_tools_panel_clear_drops_the_filter() -> Result<()> {
    // -- Setup & Fixtures: rows and a query from an earlier cycle.
    let mut state = tools_state();
    for ch in "wr".chars() {
        state.status.tools.append_query_char(ch);
    }
    assert_eq!(state.status.tools.query(), "wr");

    // -- Exec
    state.begin_tools_panel_refresh();

    // -- Check: the rows, the selection, and the filter are gone.
    assert!(state.status.tools.rows.is_empty());
    assert_eq!(state.status.tools.selection, 0);
    assert_eq!(state.status.tools.query(), "");
    Ok(())
}

// region:    --- Test Support

/// An AppState holding the three-tool fact row set.
fn tools_state() -> AppState {
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions { rows: tools_rows() });
    state
}

fn tool_row(name: &str, action: ToolPermissionAction, visible: bool) -> ToolPermissionRow {
    ToolPermissionRow {
        name: name.to_string(),
        action,
        visible,
    }
}

fn tools_rows() -> Vec<ToolPermissionRow> {
    vec![
        tool_row("read", ToolPermissionAction::Allow, true),
        tool_row("bash", ToolPermissionAction::Ask, true),
        tool_row("write", ToolPermissionAction::Deny, false),
    ]
}

/// `count` rows named `tool-<idx>`.
fn tool_rows_named(count: usize) -> Vec<ToolPermissionRow> {
    (0..count)
        .map(|idx| tool_row(&format!("tool-{idx}"), ToolPermissionAction::Allow, true))
        .collect()
}

// endregion: --- Test Support

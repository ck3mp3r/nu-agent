use super::*;

use crate::interaction::cancel::CancelController;
use crate::test_support::deliver_outbound;
use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_runtime::bus::FactRecord;
use agnt_runtime::orchestrator::events::{OrchestratorEvent, UiRequest};
use agnt_runtime::protocol::contracts::SharedUiAction;

/// Opening the Tools panel through the shared action drops the earlier rows,
/// queues the refresh hand, and the drain publishes it once.
#[test]
fn test_tools_refresh_opens_on_shared_action() -> Result<()> {
    // -- Setup & Fixtures: an earlier fact filled the panel.
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions { rows: tools_rows() });
    assert_eq!(state.status.tools.rows.len(), 3);

    // -- Exec: the action opens the panel with no earlier row and queues the
    // refresh concern; the drain publishes one request and a repeat publishes none.
    assert!(state.execute_shared_ui_action(SharedUiAction::Tools));
    assert_eq!(state.info_panel, Some(InfoPanel::Tools));
    assert!(state.status.tools.rows.is_empty());
    assert!(state.pending_tools_refresh);
    let events = deliver_outbound(&mut state, &CancelController::default());
    let again = deliver_outbound(&mut state, &CancelController::default());

    // -- Check: exactly one request out, and no repeat.
    assert_eq!(tools_refresh_requests(&events), 1);
    assert!(again.is_empty());
    Ok(())
}

/// Confirming the Tools row in the command palette opens the fresh cycle too.
#[test]
fn test_tools_refresh_opens_on_palette_confirm() -> Result<()> {
    // -- Setup & Fixtures: an earlier fact filled the panel, then Ctrl-P, nine
    // rows down, Enter lands on Tools.
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions { rows: tools_rows() });
    let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::CtrlP), None);
    for _ in 0..9 {
        let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Down), None);
    }
    let _ = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);

    // -- Check: the panel is open with no earlier row, and the concern is queued.
    assert_eq!(state.info_panel, Some(InfoPanel::Tools));
    assert!(state.status.tools.rows.is_empty());
    assert!(state.pending_tools_refresh);

    // -- Exec: the drain publishes the hand the palette row queued.
    let events = deliver_outbound(&mut state, &CancelController::default());

    // -- Check
    assert_eq!(tools_refresh_requests(&events), 1);
    Ok(())
}

/// The other info panels never queue a Tools refresh.
#[test]
fn test_tools_refresh_ignores_other_panels() -> Result<()> {
    for action in [
        SharedUiAction::Help,
        SharedUiAction::Status,
        SharedUiAction::Mcps,
        SharedUiAction::Skills,
        SharedUiAction::Plugins,
    ] {
        // -- Setup & Fixtures
        let mut state = AppState::default();

        // -- Exec
        assert!(state.execute_shared_ui_action(action));
        let events = deliver_outbound(&mut state, &CancelController::default());

        // -- Check
        assert!(!state.pending_tools_refresh);
        assert_eq!(tools_refresh_requests(&events), 0);
    }
    Ok(())
}

// region:    --- Test Support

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

fn tools_refresh_requests(events: &[OrchestratorEvent]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                OrchestratorEvent::UiRequest(UiRequest::RefreshToolsPanel)
            )
        })
        .count()
}

// endregion: --- Test Support

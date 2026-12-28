use std::time::{Duration, Instant};

use crate::interaction::cancel::CancelController;
use crate::state::*;
use crate::test_support::{deliver_outbound, fold_narration, system_message};
use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_runtime::bus::{FactRecord, McpServerUsability};
use agnt_runtime::orchestrator::events::{OrchestratorEvent, UiRequest};
use agnt_runtime::protocol::events::{NoticeKind, Usage};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a completion reports reasoning tokens, THE status footer SHOWS the
/// count beside the totals; an absent count stays absent.
#[test]
fn status_string_shows_reported_reasoning_tokens() -> Result<()> {
    // -- Setup & Fixtures: a completion whose wire reported the count.
    let mut state = AppState::default();
    state
        .status
        .tokens
        .record_token_usage(10, 20, Some(30), Some(7));

    // -- Exec
    let reported = state.status.tokens.footer_usage().text();

    // -- Check
    assert!(
        reported.contains("7 thinking"),
        "the footer shows the reported count: {reported:?}"
    );

    // -- Setup & Fixtures: a call that reported none.
    state
        .status
        .tokens
        .record_token_usage(11, 21, Some(32), None);

    // -- Exec
    let absent = state.status.tokens.footer_usage().text();

    // -- Check
    assert!(
        !absent.contains("thinking"),
        "an absent count stays absent: {absent:?}"
    );
    Ok(())
}

#[test]
fn reduce_fact_record_updates_status_fields() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec & Check: model identity.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::ActiveModelIdentity(
                agnt_kernel::ActiveModel::new("gpt-4")
            ))
    );
    assert_eq!(state.status.identity.active_model.identity(), "gpt-4");

    // -- Exec & Check: a levelled model keeps the level beside the identity.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::ActiveModelIdentity(agnt_kernel::ActiveModel {
                model: "gpt-4".to_string(),
                level: Some("none".to_string()),
            },))
    );
    assert_eq!(
        state.status.identity.active_model.level.as_deref(),
        Some("none"),
        "the fold stores the level as the word the record carried"
    );
    assert_eq!(state.status.identity.active_model.identity(), "gpt-4#none");

    // -- Exec & Check: agent identity.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::ActiveAgentIdentity("planner".to_string()))
    );
    assert_eq!(
        state.status.identity.active_agent_identity.as_deref(),
        Some("planner")
    );

    // -- Exec & Check: persona icon.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::ActivePersonaIcon(Some("🦀".to_string())))
    );
    assert_eq!(
        state.status.identity.active_persona_icon.as_deref(),
        Some("🦀")
    );

    // -- Exec & Check: context window max tokens.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::ContextWindowMaxTokens(Some(128_000)))
    );
    assert_eq!(state.status.tokens.context_window_max_tokens, Some(128_000));

    // -- Exec & Check: mcp server state and the llm-visible total.
    state.status.mcp.set_mcp_servers(vec![McpServerState {
        name: "server-a".to_string(),
        state: McpServerUsabilityState::Disabled,
    }]);
    assert!(state.status.reduce_fact_record(FactRecord::McpServerState {
        server: "server-a".to_string(),
        state: McpServerUsability::Enabled,
        error: None,
    }));
    assert_eq!(
        state.status.mcp.mcp_servers[0].state,
        McpServerUsabilityState::Enabled
    );
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::McpVisibleToolTotal(3))
    );
    assert_eq!(state.status.mcp.llm_visible_mcp_tool_count, 3);

    // -- Exec & Check: a failure reason rides the state snapshot.
    assert!(state.status.reduce_fact_record(FactRecord::McpServerState {
        server: "server-a".to_string(),
        state: McpServerUsability::Failed,
        error: Some("handshake refused".to_string()),
    }));
    assert_eq!(
        state.status.mcp.failed_mcp_servers_with_reasons(),
        vec![("server-a", Some("handshake refused"))]
    );

    // -- Exec & Check: per-server visible tool count.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::McpVisibleToolCount {
                server: "server-a".to_string(),
                count: 5,
            })
    );
    assert_eq!(
        state
            .status
            .mcp
            .mcp_visible_tool_count_for_server_name("server-a"),
        5
    );

    // -- Exec & Check: per-server visible tool names are sorted.
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::McpVisibleToolNames {
                server: "server-a".to_string(),
                names: vec!["b".to_string(), "a".to_string()],
            })
    );
    assert_eq!(
        state
            .status
            .mcp
            .mcp_visible_tool_names_for_server_name("server-a"),
        vec!["a".to_string(), "b".to_string()]
    );

    // -- Exec & Check: a family the status line does not show reports false.
    assert!(
        !state
            .status
            .reduce_fact_record(FactRecord::SessionUsage(Usage {
                input_tokens: 0,
                output_tokens: 0,
                total_tokens: None,
                reasoning_tokens: None,
                cost: None,
                cost_complete: true,
            }))
    );
    Ok(())
}

#[test]
fn status_message_kind_and_warning_events() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec & Check: a warning system message sets the line and warning kind.
    assert!(fold_narration(
        &mut state,
        system_message(NoticeKind::Warning, "hello"),
    ));
    assert_eq!(state.status.message.status_line(), "hello");
    assert_eq!(state.status.message.kind(), StatusMessageKind::Warning);

    // -- Exec & Check: set_message resets the kind to neutral.
    state.status.message.set_message("info");
    assert_eq!(state.status.message.kind(), StatusMessageKind::Neutral);

    // -- Exec & Check: clear empties the line and resets the kind.
    state.status.message.set_warning("warned");
    state.status.message.clear();
    assert!(state.status.message.status_line().is_empty());
    assert_eq!(state.status.message.kind(), StatusMessageKind::Neutral);
    Ok(())
}

#[test]
fn status_message_set_notice_sets_notice_kind_and_never_expires() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    state.status.message.set_notice("Turn stopped");

    // -- Check: the kind is Notice and the message is pending.
    assert_eq!(state.status.message.kind(), StatusMessageKind::Notice);
    assert_eq!(state.status.message.status_line(), "Turn stopped");
    assert!(state.status.message.is_pending());

    // -- Check: a Notice never expires on the clock — not at the neutral TTL,
    // not far in the future. The next turn start clears it instead.
    assert!(!state.status.message.expired(Instant::now()));
    assert!(
        !state
            .status
            .message
            .expired(Instant::now() + Duration::from_secs(5))
    );
    assert!(
        !state
            .status
            .message
            .expired(Instant::now() + Duration::from_secs(3600))
    );
    Ok(())
}

#[test]
fn status_message_expiry_matrix() -> Result<()> {
    // -- Setup & Fixtures
    let far_future = Instant::now() + Duration::from_secs(3600);

    // -- Exec & Check: an unstamped message never expires.
    let state = AppState::default();
    assert!(!state.status.message.expired(far_future));

    // -- Exec & Check: a neutral message expires after the neutral TTL.
    let mut neutral = AppState::default();
    neutral.status.message.set_message("info");
    assert!(!neutral.status.message.expired(Instant::now()));
    assert!(
        neutral
            .status
            .message
            .expired(Instant::now() + Duration::from_secs(5))
    );

    // -- Exec & Check: a warning expires after the warning TTL.
    let mut warning = AppState::default();
    warning.status.message.set_warning("warned");
    assert!(
        !warning
            .status
            .message
            .expired(Instant::now() + Duration::from_secs(5))
    );
    assert!(
        warning
            .status
            .message
            .expired(Instant::now() + Duration::from_secs(15))
    );

    // -- Exec & Check: clear resets written_at so the message never expires.
    let mut cleared = AppState::default();
    cleared.status.message.set_message("info");
    cleared.status.message.clear();
    assert!(!cleared.status.message.expired(far_future));

    // -- Exec & Check: a `now` before written_at reports false, not panic.
    let mut past = AppState::default();
    let before = Instant::now() - Duration::from_secs(1);
    past.status.message.set_message("info");
    assert!(!past.status.message.expired(before));
    Ok(())
}

#[test]
fn status_message_pending_lifecycle() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec & Check: not pending by default.
    assert!(!state.status.message.is_pending());

    // -- Exec & Check: pending after set_message.
    state.status.message.set_message("info");
    assert!(state.status.message.is_pending());

    // -- Exec & Check: pending after set_warning.
    state.status.message.set_warning("warned");
    assert!(state.status.message.is_pending());

    // -- Exec & Check: not pending after clear.
    state.status.message.clear();
    assert!(!state.status.message.is_pending());
    Ok(())
}

// region:    --- Tools panel

/// WHEN the palette reads the Tools action, THE mapping SHALL resolve position 9
/// to the Tools row and its info panel, and the first nine positions SHALL keep
/// their current actions.
#[test]
fn palette_tools_maps_position_nine() -> Result<()> {
    // -- Setup & Fixtures
    let action = CommandPaletteAction::Tools;

    // -- Exec
    let panel = action.info_panel();
    let label = action.label();

    // -- Check
    assert_eq!(panel, Some(InfoPanel::Tools));
    assert_eq!(label, "Tools", "position 9 is the launcher's Tools row");
    assert_eq!(
        CommandPaletteAction::PALETTE_ACTIONS,
        &[
            CommandPaletteAction::Help,
            CommandPaletteAction::Status,
            CommandPaletteAction::Mcps,
            CommandPaletteAction::Skills,
            CommandPaletteAction::Plugins,
            CommandPaletteAction::Models,
            CommandPaletteAction::Agents,
            CommandPaletteAction::Sessions,
            CommandPaletteAction::Theme,
            CommandPaletteAction::Tools,
        ]
    );
    Ok(())
}

/// WHEN a fresh Tools panel cycle begins over a state carrying earlier fact rows,
/// THE panel SHALL drop every earlier row and queue the refresh concern.
#[test]
fn begin_tools_panel_refresh_clears() -> Result<()> {
    // -- Setup & Fixtures: an earlier fact filled the panel.
    let mut state = AppState::default();
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions { rows: tools_rows() });
    assert_eq!(state.status.tools.rows.len(), 3);

    // -- Exec
    state.begin_tools_panel_refresh();

    // -- Check: no row of the earlier fact survives the open cycle, and the
    // concern is queued.
    assert!(state.status.tools.rows.is_empty());
    assert_eq!(state.status.tools.selection, 0);
    assert!(state.pending_tools_refresh);
    Ok(())
}

/// WHEN the refresh concern is queued and the drain runs, THE drain SHALL publish
/// exactly one `RefreshToolsPanel` request; repeated queuings collapse into the one
/// concern, and a second drain without a new concern publishes nothing.
#[test]
fn tools_refresh_request_published() -> Result<()> {
    // -- Setup & Fixtures: two queuings before any drain.
    let mut state = AppState::default();
    let cancel = CancelController::default();
    state.begin_tools_panel_refresh();
    state.begin_tools_panel_refresh();

    // -- Exec
    let first = deliver_outbound(&mut state, &cancel);
    let second = deliver_outbound(&mut state, &cancel);

    // -- Check
    assert_eq!(
        tools_refresh_requests(&first),
        1,
        "the repeated queuings publish one request"
    );
    assert_eq!(
        tools_refresh_requests(&second),
        0,
        "a drain with no new concern publishes nothing"
    );
    Ok(())
}

/// WHEN a `ToolPermissions` fact is reduced, THE panel state SHALL replace its
/// rows with the fact's rows, keeping each row's name, action, and visibility.
#[test]
fn tool_permissions_fact_reduced() -> Result<()> {
    // -- Setup & Fixtures: a first fact, then the fresh rows of a second one.
    let mut state = AppState::default();
    let earlier = vec![tool_row("write", ToolPermissionAction::Deny, false)];
    let fresh = tools_rows();
    state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions {
            rows: earlier.clone(),
        });
    assert_eq!(state.status.tools.rows, earlier);

    // -- Exec
    let changed = state
        .status
        .reduce_fact_record(FactRecord::ToolPermissions {
            rows: fresh.clone(),
        });

    // -- Check: the fresh rows replace the earlier ones whole, as the fact carried
    // them.
    assert!(changed);
    assert_eq!(state.status.tools.rows, fresh);
    assert_eq!(
        state.status.tools.rows,
        vec![
            tool_row("read", ToolPermissionAction::Allow, true),
            tool_row("bash", ToolPermissionAction::Ask, true),
            tool_row("write", ToolPermissionAction::Deny, false),
        ]
    );
    Ok(())
}

// endregion: --- Tools panel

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

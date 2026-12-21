use super::*;

use agnt_runtime::bus::{FactRecord, McpServerUsability};
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

/// One server, as the startup projection carries it: the enabled ones are
/// connecting, the rest sit where the config put them.
fn connecting(name: &str, enabled: bool) -> McpServerLifecycle {
    McpServerLifecycle {
        name: name.to_string(),
        configured: true,
        enabled,
        connected: false,
        connecting: enabled,
        visible_tool_names: Vec::new(),
        failure_reason: None,
    }
}

/// WHEN the startup projection carries a connecting server, THEN its row SHALL
/// read as connecting: neither up nor failed before the connect answers.
#[test]
fn connecting_projection_rows_show_the_connecting_state() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = RuntimeCoordinator::new(120, 40, Some(false));

    // -- Exec
    coordinator
        .set_mcp_lifecycle_projection(vec![connecting("k8s", true), connecting("legacy", false)]);

    // -- Check
    let mcp = &coordinator.state.status.mcp;
    assert_eq!(
        mcp.mcp_servers[0].state,
        McpServerUsabilityState::Connecting,
        "an enabled server whose connect is in flight is connecting"
    );
    assert_eq!(
        mcp.mcp_servers[0].state.icon(),
        agnt_render::catalog::panel::MCP_ICON_CONNECTING
    );
    assert_eq!(
        mcp.mcp_servers[1].state,
        McpServerUsabilityState::Disabled,
        "a server the config turned off is not connecting"
    );
    assert_eq!(mcp.mcp_counts(), (2, 0, 1, 1, 0));
    Ok(())
}

/// WHEN the connect batch lands, THEN the facts SHALL settle the connecting
/// rows, their counts, and their tool names with no user action.
#[test]
fn attach_facts_settle_the_connecting_rows() -> Result<()> {
    // -- Setup & Fixtures: two connecting rows, as startup seeds them.
    let mut coordinator = RuntimeCoordinator::new(120, 40, Some(false));
    coordinator.set_mcp_lifecycle_projection(vec![connecting("gh", true), connecting("k8s", true)]);
    assert_eq!(coordinator.state.status.mcp.mcp_counts(), (2, 0, 2, 0, 0));

    // -- Exec: the facts the attach publishes.
    for fact in [
        FactRecord::McpServerState {
            server: "k8s".to_string(),
            state: McpServerUsability::Enabled,
            error: None,
        },
        FactRecord::McpServerState {
            server: "gh".to_string(),
            state: McpServerUsability::Failed,
            error: Some("initialize handshake did not complete within 10s".to_string()),
        },
        FactRecord::McpVisibleToolTotal(2),
        FactRecord::McpVisibleToolCount {
            server: "k8s".to_string(),
            count: 2,
        },
        FactRecord::McpVisibleToolNames {
            server: "k8s".to_string(),
            names: vec!["k8s__delete_pod".to_string(), "k8s__list_pods".to_string()],
        },
    ] {
        coordinator.state.status.reduce_fact_record(fact);
    }

    // -- Check: the rows settled.
    let mcp = &coordinator.state.status.mcp;
    assert_eq!(mcp.mcp_servers[0].state, McpServerUsabilityState::Failed);
    assert_eq!(mcp.mcp_servers[1].state, McpServerUsabilityState::Enabled);
    assert_eq!(mcp.mcp_counts(), (2, 1, 0, 0, 1));

    // -- Check: the counts and the names the panel reads moved with them.
    assert_eq!(mcp.llm_visible_mcp_tool_count(), 2);
    assert_eq!(mcp.mcp_visible_tool_count_for_server_name("k8s"), 2);
    assert_eq!(
        mcp.mcp_visible_tool_names_for_server_name("k8s"),
        vec!["k8s__delete_pod".to_string(), "k8s__list_pods".to_string()]
    );
    assert_eq!(
        mcp.failed_mcp_servers_with_reasons(),
        vec![(
            "gh",
            Some("initialize handshake did not complete within 10s")
        )]
    );
    Ok(())
}

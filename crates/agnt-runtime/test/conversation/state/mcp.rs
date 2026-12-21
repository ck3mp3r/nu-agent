use super::*;

use std::collections::{BTreeMap, BTreeSet};

use crate::conversation::test_helpers::{mcp_server_config, mcp_tool, tool_definition_named};
use crate::tools::handler::McpToolRegistry;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

fn mcp_state_with_k8s_tools() -> Result<(McpState, Vec<ToolDefinition>)> {
    let registry = McpToolRegistry::from_tools(vec![
        mcp_tool("k8s", "k8s__list_pods", "list_pods"),
        mcp_tool("k8s", "k8s__delete_pod", "delete_pod"),
    ])
    .map_err(|e| format!("registry: {e:?}"))?;

    let configs = vec![mcp_server_config("k8s", true)];

    let tool_definitions = vec![
        tool_definition_named("read")?,
        tool_definition_named("k8s__list_pods")?,
        tool_definition_named("k8s__delete_pod")?,
    ];

    let state = McpState::new(None, vec![], configs, None, registry, 20_000, None);

    Ok((state, tool_definitions))
}

#[tokio::test]
async fn disable_returns_disabled_state() -> Result<()> {
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_k8s_tools()?;
    let handle = rig::tool::server::ToolServer::new().run();

    let result = mcp_state
        .set_mcp_server_enabled(&handle, "k8s", false, &mut tool_definitions)
        .await
        .map_err(|e| format!("set_mcp_server_enabled should not error: {e:?}"))?;

    assert_eq!(result, McpUsabilityState::Disabled);
    Ok(())
}

#[tokio::test]
async fn disable_marks_server_as_not_enabled_in_registry() -> Result<()> {
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_k8s_tools()?;
    let handle = rig::tool::server::ToolServer::new().run();

    mcp_state
        .set_mcp_server_enabled(&handle, "k8s", false, &mut tool_definitions)
        .await
        .map_err(|e| format!("set_mcp_server_enabled should not error: {e:?}"))?;

    assert!(!mcp_state.mcp_registry().is_server_enabled("k8s"));
    Ok(())
}

#[tokio::test]
async fn disable_makes_tools_invisible_via_registry_contains() -> Result<()> {
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_k8s_tools()?;
    let handle = rig::tool::server::ToolServer::new().run();

    assert!(mcp_state.mcp_registry().contains("k8s__list_pods"));
    assert!(mcp_state.mcp_registry().contains("k8s__delete_pod"));

    mcp_state
        .set_mcp_server_enabled(&handle, "k8s", false, &mut tool_definitions)
        .await
        .map_err(|e| format!("set_mcp_server_enabled should not error: {e:?}"))?;

    assert!(!mcp_state.mcp_registry().contains("k8s__list_pods"));
    assert!(!mcp_state.mcp_registry().contains("k8s__delete_pod"));
    Ok(())
}

#[tokio::test]
async fn disable_leaves_non_target_server_tools_enabled() -> Result<()> {
    let registry = McpToolRegistry::from_tools(vec![
        mcp_tool("k8s", "k8s__list_pods", "list_pods"),
        mcp_tool("gh", "gh__list_prs", "list_prs"),
    ])
    .map_err(|e| format!("registry: {e:?}"))?;

    let configs = vec![
        mcp_server_config("k8s", true),
        mcp_server_config("gh", true),
    ];

    let mut tool_definitions = vec![
        tool_definition_named("read")?,
        tool_definition_named("k8s__list_pods")?,
        tool_definition_named("gh__list_prs")?,
    ];

    let mut mcp_state = McpState::new(None, vec![], configs, None, registry, 20_000, None);
    let handle = rig::tool::server::ToolServer::new().run();

    mcp_state
        .set_mcp_server_enabled(&handle, "k8s", false, &mut tool_definitions)
        .await
        .map_err(|e| format!("set_mcp_server_enabled should not error: {e:?}"))?;

    assert!(!mcp_state.mcp_registry().contains("k8s__list_pods"));
    assert!(mcp_state.mcp_registry().contains("gh__list_prs"));
    assert!(mcp_state.mcp_registry().is_server_enabled("gh"));
    Ok(())
}

#[tokio::test]
async fn disable_then_reenable_via_registry_toggle_restores_visibility() -> Result<()> {
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_k8s_tools()?;
    let handle = rig::tool::server::ToolServer::new().run();

    mcp_state
        .set_mcp_server_enabled(&handle, "k8s", false, &mut tool_definitions)
        .await
        .map_err(|e| format!("disable should succeed: {e:?}"))?;

    assert!(!mcp_state.mcp_registry().contains("k8s__list_pods"));

    let result = mcp_state
        .set_mcp_server_enabled(&handle, "k8s", true, &mut tool_definitions)
        .await
        .map_err(|e| format!("re-enable should not error on connection failure: {e:?}"))?;

    assert_eq!(result, McpUsabilityState::Failed);
    assert!(!mcp_state.mcp_registry().is_server_enabled("k8s"));
    Ok(())
}

/// A server whose connect always fails: the stdio transport with no command.
fn mcp_state_with_unconnectable_server() -> Result<(McpState, Vec<ToolDefinition>)> {
    let registry =
        McpToolRegistry::from_tools(vec![mcp_tool("k8s", "k8s__list_pods", "list_pods")])
            .map_err(|e| format!("registry: {e:?}"))?;

    let mut config = mcp_server_config("k8s", true);
    config.transport = crate::tools::mcp::config::McpTransportType::Stdio;
    config.command = None;

    let tool_definitions = vec![tool_definition_named("read")?];
    let state = McpState::new(None, vec![], vec![config], None, registry, 20_000, None);

    Ok((state, tool_definitions))
}

/// WHEN the toggle's connect fails, THE runtime state SHALL carry the reason and
/// the lifecycle projection SHALL show the server down: the panel's error row
/// reads the reason instead of `Error: None`.
#[tokio::test]
async fn failed_toggle_records_the_reason() -> Result<()> {
    // -- Setup & Fixtures
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_unconnectable_server()?;
    let handle = rig::tool::server::ToolServer::new().run();

    // -- Exec
    let result = mcp_state
        .set_mcp_server_enabled(&handle, "k8s", true, &mut tool_definitions)
        .await
        .map_err(|e| format!("a failed connect must not error the toggle: {e:?}"))?;

    // -- Check: the state carries the reason, one control-free row.
    assert_eq!(result, McpUsabilityState::Failed);
    let reason = mcp_state
        .mcp_failure_reason("k8s")
        .ok_or("the failed connect must carry its reason")?;
    assert!(
        reason.contains("requires command"),
        "the carried reason must name the cause, got: {reason}"
    );
    assert!(!reason.chars().any(char::is_control));

    // -- Check: the projection shows the server down after the failed toggle.
    let lifecycle = mcp_state
        .mcp_lifecycle_projection()
        .iter()
        .find(|server| server.name == "k8s")
        .ok_or("the projection must list the toggled server")?;
    assert!(!lifecycle.connected);
    Ok(())
}

/// WHEN a failed server is disabled, THE recorded reason SHALL NOT outlive the
/// failure it describes.
#[tokio::test]
async fn a_failure_reason_does_not_outlive_the_failure() -> Result<()> {
    // -- Setup & Fixtures
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_unconnectable_server()?;
    let handle = rig::tool::server::ToolServer::new().run();
    mcp_state
        .set_mcp_server_enabled(&handle, "k8s", true, &mut tool_definitions)
        .await
        .map_err(|e| format!("a failed connect must not error the toggle: {e:?}"))?;

    // -- Exec: disabling the server drops the failure it no longer describes.
    mcp_state
        .set_mcp_server_enabled(&handle, "k8s", false, &mut tool_definitions)
        .await
        .map_err(|e| format!("disable should not error: {e:?}"))?;

    // -- Check
    assert_eq!(mcp_state.mcp_failure_reason("k8s"), None);
    Ok(())
}

/// IF the attach receives an empty batch, THEN the runtime state SHALL NOT
/// change and the attach SHALL succeed.
#[test]
fn an_empty_batch_leaves_the_runtime_state_unchanged() -> Result<()> {
    // -- Setup & Fixtures
    let (mut mcp_state, mut tool_definitions) = mcp_state_with_k8s_tools()?;
    let definitions_before: Vec<String> = tool_definitions
        .iter()
        .map(|tool| tool.name.as_str().to_string())
        .collect();
    let projection_before = mcp_state.mcp_lifecycle_projection().to_vec();
    let batch = McpRuntime::new(vec![], BTreeSet::new(), vec![], BTreeMap::new());

    // -- Exec
    mcp_state
        .attach_mcp_connect_batch(batch, &mut tool_definitions)
        .map_err(|e| format!("an empty batch must not error: {e}"))?;

    // -- Check: no tool definition, registry entry, server state, or lifecycle
    // row moved.
    let definitions_after: Vec<String> = tool_definitions
        .iter()
        .map(|tool| tool.name.as_str().to_string())
        .collect();
    assert_eq!(definitions_after, definitions_before);
    assert_eq!(
        mcp_state.mcp_lifecycle_projection(),
        projection_before.as_slice()
    );
    assert!(mcp_state.mcp_registry().is_server_enabled("k8s"));
    assert!(mcp_state.mcp_registry().contains("k8s__list_pods"));
    assert_eq!(mcp_state.mcp_failure_reason("k8s"), None);
    Ok(())
}

/// WHEN the attach receives a batch with k connected servers, THEN the tool
/// definitions, the registry, and the sessions SHALL carry those k servers,
/// and a tool visible before the attach SHALL stay visible.
#[test]
fn a_connected_batch_joins_the_tools_the_registry_and_the_sessions() -> Result<()> {
    // -- Setup & Fixtures
    let registry = McpToolRegistry::from_tools(vec![mcp_tool("gh", "gh__list_prs", "list_prs")])
        .map_err(|e| format!("registry: {e:?}"))?;
    let configs = vec![
        mcp_server_config("gh", true),
        mcp_server_config("k8s", true),
        mcp_server_config("argo", true),
    ];
    let mut tool_definitions = vec![
        tool_definition_named("read")?,
        tool_definition_named("gh__list_prs")?,
    ];
    let mut mcp_state = McpState::new(None, vec![], configs, None, registry, 20_000, None);

    let batch = McpRuntime::new(
        vec![],
        BTreeSet::from(["k8s".to_string(), "argo".to_string()]),
        vec![
            mcp_tool("k8s", "k8s__list_pods", "list_pods"),
            mcp_tool("argo", "argo__get_app", "get_app"),
        ],
        BTreeMap::new(),
    );

    // -- Exec
    mcp_state
        .attach_mcp_connect_batch(batch, &mut tool_definitions)
        .map_err(|e| format!("a connected batch must not error: {e}"))?;

    // -- Check: the tool definitions carry the batch's tools and keep the old.
    let names: Vec<&str> = tool_definitions
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["read", "gh__list_prs", "k8s__list_pods", "argo__get_app"]
    );

    // -- Check: the registry carries and enables the batch's servers, and the
    // server that was already up stays enabled.
    for server in ["gh", "k8s", "argo"] {
        assert!(
            mcp_state.mcp_registry().is_server_enabled(server),
            "server '{server}' must be enabled"
        );
    }
    for tool in ["gh__list_prs", "k8s__list_pods", "argo__get_app"] {
        assert!(
            mcp_state.mcp_registry().contains(tool),
            "tool '{tool}' must be visible"
        );
    }

    // -- Check: the projection marks the batch's servers connected with their
    // tools, and leaves a server the batch did not carry disconnected.
    let projection = mcp_state.mcp_lifecycle_projection().to_vec();
    for (server, expected_tool) in [("k8s", "k8s__list_pods"), ("argo", "argo__get_app")] {
        let row = projection
            .iter()
            .find(|row| row.name == server)
            .ok_or_else(|| format!("the projection must list {server}"))?;
        assert!(row.connected, "server '{server}' must be connected");
        assert_eq!(row.visible_tool_names, vec![expected_tool.to_string()]);
    }
    let gh = projection
        .iter()
        .find(|row| row.name == "gh")
        .ok_or("the projection must list gh")?;
    assert!(!gh.connected);
    assert_eq!(gh.visible_tool_names, vec!["gh__list_prs".to_string()]);
    Ok(())
}

/// WHEN the batch records a failure for a server, THEN the attach SHALL record
/// the collapsed reason and SHALL NOT put the server in the registry.
#[test]
fn a_failed_server_lands_in_the_failure_map_and_stays_out_of_the_registry() -> Result<()> {
    // -- Setup & Fixtures
    let configs = vec![
        mcp_server_config("gh", true),
        mcp_server_config("k8s", true),
    ];
    let mut tool_definitions = vec![tool_definition_named("read")?];
    let mut mcp_state = McpState::new(
        None,
        vec![],
        configs,
        None,
        McpToolRegistry::empty(),
        20_000,
        None,
    );

    let reason = "initialize handshake did not complete within 10s";
    let batch = McpRuntime::new(
        vec![],
        BTreeSet::from(["gh".to_string()]),
        vec![mcp_tool("gh", "gh__list_prs", "list_prs")],
        BTreeMap::from([("k8s".to_string(), reason.to_string())]),
    );

    // -- Exec
    mcp_state
        .attach_mcp_connect_batch(batch, &mut tool_definitions)
        .map_err(|e| format!("a batch with a failed server must not error: {e}"))?;

    // -- Check: the failure map carries the reason the batch gave, one row.
    assert_eq!(mcp_state.mcp_failure_reason("k8s"), Some(reason));

    // -- Check: the failed server is out of the registry, the healthy one is in
    // it with its tool.
    assert!(!mcp_state.mcp_registry().is_server_enabled("k8s"));
    assert!(!mcp_state.mcp_registry().contains("k8s__list_pods"));
    assert!(mcp_state.mcp_registry().is_server_enabled("gh"));
    assert!(mcp_state.mcp_registry().contains("gh__list_prs"));
    let names: Vec<&str> = tool_definitions
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, vec!["read", "gh__list_prs"]);

    // -- Check: the projection shows the failed server down.
    let projection = mcp_state.mcp_lifecycle_projection().to_vec();
    let k8s = projection
        .iter()
        .find(|row| row.name == "k8s")
        .ok_or("the projection must list k8s")?;
    assert!(!k8s.connected);
    Ok(())
}

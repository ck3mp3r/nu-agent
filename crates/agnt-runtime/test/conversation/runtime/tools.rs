use super::*;

// ========================================================================
// Tool visibility tests
// ========================================================================

#[test]
fn active_tool_definitions_returns_empty_when_no_tools() {
    // Characterise active_tool_definitions (runtime.rs:753-759).
    // Delegates to LlmVisibleTools::llm_visible with the runtime's
    // tool_definitions, mcp_registry, and permissions.
    use crate::tools::{
        authz::PermissionsConfig,
        handler::{LlmVisibleTools, McpToolRegistry},
    };

    let tool_definitions: Vec<ToolDefinition> = vec![];
    let mcp_registry = McpToolRegistry::empty();
    let permissions = PermissionsConfig::safe_defaults(true);

    let result = tool_definitions.llm_visible(&mcp_registry, &permissions);

    assert!(result.is_empty());
}

// ========================================================================
// Phase G: ToolState characterisation tests
// ========================================================================

#[test]
fn tool_state_active_definitions_empty_when_no_tools() {
    // Characterise active_tool_definitions: with empty tool_definitions,
    // the method applies LlmVisibleTools::llm_visible
    // and returns an empty Vec.
    use crate::tools::{
        authz::PermissionsConfig,
        handler::{LlmVisibleTools, McpToolRegistry},
    };

    let tool_definitions: Vec<ToolDefinition> = vec![];
    let mcp_registry = McpToolRegistry::empty();
    let permissions = PermissionsConfig::safe_defaults(true);

    let result = tool_definitions.llm_visible(&mcp_registry, &permissions);

    assert!(
        result.is_empty(),
        "active_tool_definitions must return empty Vec when no tools defined"
    );
}

#[test]
fn tool_state_baseline_is_reset_source() -> Result<()> {
    // Characterise that baseline_tool_definitions serves as the reset
    // source: cloning baseline into tool_definitions restores initial state.

    let _tool_definitions: Vec<ToolDefinition> = vec![];
    let baseline_tool_definitions: Vec<ToolDefinition> = vec![ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new("test_tool")?,
        description: "".to_string(),
        parameters: serde_json::json!({}),
    }];

    // Simulate switch_agent reset: tool_definitions = baseline_tool_definitions.clone()
    let tool_definitions = baseline_tool_definitions.clone();

    assert_eq!(
        tool_definitions.len(),
        1,
        "after reset, tool_definitions must match baseline length"
    );
    assert_eq!(tool_definitions[0].name, "test_tool");
    Ok(())
}

// ========================================================================
// Tool permission snapshot tests
// ========================================================================

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};

use crate::conversation::test_helpers::{mcp_tool, tool_definition_named};
use crate::protocol::ToolPermissionSnapshot;
use crate::tools::authz::{PermissionsConfig, PermissionsOverlay};
use crate::tools::handler::McpToolRegistry;

use super::harness::{RuntimeFixture, make_runtime_with_mcp, text_model};

/// A runtime over a catalog of `tool_names` whose effective permissions carry
/// `overlay` over the safe defaults.
fn fixture_with_permissions(
    tool_names: &[&str],
    overlay: PermissionsOverlay,
) -> Result<RuntimeFixture> {
    let definitions = tool_names
        .iter()
        .map(|name| tool_definition_named(name))
        .collect::<core::result::Result<Vec<_>, _>>()?;
    let mut fixture =
        make_runtime_with_mcp(text_model("unused"), McpToolRegistry::empty(), definitions)?;
    fixture.runtime.permission_state.set_permissions(
        PermissionsConfig::safe_defaults(true).with_overlay(&overlay),
        "test permissions summary".to_string(),
    );
    Ok(fixture)
}

/// WHEN the snapshot runs over a catalog carrying allow, ask and deny tools,
/// THEN it SHALL return one row per actionable tool, in catalog order, with the
/// action mapped onto the kernel enum and the visibility the permissions derive.
#[tokio::test]
async fn snapshot_enumerates_catalog() -> Result<()> {
    // -- Setup & Fixtures
    let overlay = PermissionsOverlay::parse_from_cli_value(&serde_json::json!({
        "*": "allow",
        "bash": "ask",
        "write": "deny",
    }))?;
    let fixture = fixture_with_permissions(&["read", "bash", "write"], overlay)?;

    // -- Exec
    let rows = fixture.runtime.tool_permission_snapshot();

    // -- Check
    assert_eq!(
        rows,
        vec![
            ToolPermissionRow {
                name: "read".to_string(),
                action: ToolPermissionAction::Allow,
                visible: true,
            },
            ToolPermissionRow {
                name: "bash".to_string(),
                action: ToolPermissionAction::Ask,
                visible: true,
            },
            ToolPermissionRow {
                name: "write".to_string(),
                action: ToolPermissionAction::Deny,
                visible: false,
            },
        ],
        "one row per tool, in catalog order, with the mapped action and visibility"
    );
    Ok(())
}

/// WHEN the effective config denies a tool, THEN its row SHALL still be in the
/// snapshot, carrying the kernel Deny action and a false visibility.
#[tokio::test]
async fn snapshot_includes_denied() -> Result<()> {
    // -- Setup & Fixtures
    let overlay = PermissionsOverlay::parse_from_cli_value(&serde_json::json!({
        "*": "allow",
        "write": "deny",
    }))?;
    let fixture = fixture_with_permissions(&["write"], overlay)?;

    // -- Exec
    let rows = fixture.runtime.tool_permission_snapshot();

    // -- Check
    assert_eq!(
        rows,
        vec![ToolPermissionRow {
            name: "write".to_string(),
            action: ToolPermissionAction::Deny,
            visible: false,
        }],
        "a denied tool keeps its row, with the deny action and a false visibility"
    );
    Ok(())
}

/// WHEN the effective config carries an ask rule for a tool, THEN its row SHALL
/// report the kernel Ask action.
#[tokio::test]
async fn snapshot_reports_ask() -> Result<()> {
    // -- Setup & Fixtures
    let overlay = PermissionsOverlay::parse_from_cli_value(&serde_json::json!({
        "*": "deny",
        "bash": "ask",
    }))?;
    let fixture = fixture_with_permissions(&["bash"], overlay)?;

    // -- Exec
    let rows = fixture.runtime.tool_permission_snapshot();

    // -- Check
    assert_eq!(
        rows,
        vec![ToolPermissionRow {
            name: "bash".to_string(),
            action: ToolPermissionAction::Ask,
            visible: true,
        }],
        "an ask rule reports the kernel ask action, and the tool stays visible"
    );
    Ok(())
}

/// WHEN a tool belongs to an MCP server that is disabled, THEN the snapshot
/// SHALL omit its row entirely: no row and no hidden row take its place.
#[tokio::test]
async fn snapshot_omits_disabled_mcp() -> Result<()> {
    // -- Setup & Fixtures
    let registry = McpToolRegistry::from_tools([
        mcp_tool("alpha", "alpha__one", "one"),
        mcp_tool("beta", "beta__two", "two"),
    ])
    .map_err(|e| format!("registry should build: {e}"))?;
    registry
        .set_server_enabled("beta", false)
        .map_err(|e| format!("the disable should hold: {e}"))?;
    let definitions = vec![
        tool_definition_named("alpha__one")?,
        tool_definition_named("beta__two")?,
        tool_definition_named("read")?,
    ];
    let fixture = make_runtime_with_mcp(text_model("unused"), registry, definitions)?;

    // -- Exec
    let rows = fixture.runtime.tool_permission_snapshot();

    // -- Check
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["alpha__one", "read"],
        "the disabled server's tool has no row at all"
    );
    Ok(())
}

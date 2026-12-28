use super::harness::*;
use super::*;

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};

use crate::bus::{FactRecord, Subscription};
use crate::conversation::test_helpers::{mcp_tool, tool_definition_named};
use crate::protocol::contracts::McpUsabilityState;
use crate::protocol::{McpManagement, ToolPermissionSnapshot};
use crate::tools::handler::McpToolRegistry;

/// A persona whose permission overlay allows every tool but denies `write`.
const ALLOWING_PERSONA: &str = r#"---
permissions:
  "*": "allow"
  write: "deny"
---
You are the allowing agent.
"#;

/// The permission rows of every `ToolPermissions` fact the subscription received.
fn published_tool_rows(subscription: &mut Subscription<FactRecord>) -> Vec<Vec<ToolPermissionRow>> {
    let mut published = Vec::new();
    while let Ok(fact) = subscription.try_recv() {
        published.push(fact);
    }
    published
        .into_iter()
        .filter_map(|fact| match fact {
            FactRecord::ToolPermissions { rows } => Some(rows),
            _ => None,
        })
        .collect()
}

/// WHEN an MCP server is disabled through the management seam, THEN the runtime
/// SHALL publish one tool permission fact whose rows are the snapshot after the
/// toggle: the disabled server's tool has no row.
#[tokio::test]
async fn test_tool_fact_toggle_publishes_updated_rows() -> Result<()> {
    // -- Setup & Fixtures
    let registry = McpToolRegistry::from_tools([
        mcp_tool("alpha", "alpha__one", "one"),
        mcp_tool("beta", "beta__two", "two"),
    ])
    .map_err(|e| format!("registry should build: {e}"))?;
    let definitions = vec![
        tool_definition_named("alpha__one")?,
        tool_definition_named("beta__two")?,
        tool_definition_named("read")?,
    ];
    let mut fixture = make_runtime_with_mcp(text_model("unused"), registry, definitions)?;
    let mut facts = fixture.runtime.bus_handle().facts().subscribe();

    // -- Exec
    let state = fixture
        .runtime
        .set_mcp_server_enabled("beta", false)
        .await
        .map_err(|e| format!("the disable must not error: {e}"))?;

    // -- Check
    assert_eq!(state, McpUsabilityState::Disabled);
    let rows = published_tool_rows(&mut facts);
    assert_eq!(
        rows.len(),
        1,
        "the toggle publishes one tool permission fact"
    );
    let names: Vec<&str> = rows[0].iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["alpha__one", "read"],
        "the disabled server's tool has no row"
    );
    assert_eq!(
        rows[0],
        fixture.runtime.tool_permission_snapshot(),
        "the fact carries the current snapshot rows"
    );
    Ok(())
}

/// WHEN an agent switch applies a persona permission overlay, THEN the runtime
/// SHALL publish one tool permission fact whose rows equal the current snapshot
/// rows: the overlay's allow and deny reach the rows.
#[tokio::test]
async fn test_tool_fact_agent_switch_publishes_snapshot_rows() -> Result<()> {
    // -- Setup & Fixtures
    let definitions = vec![
        tool_definition_named("read")?,
        tool_definition_named("bash")?,
        tool_definition_named("write")?,
    ];
    let mut fixture =
        make_runtime_with_mcp(text_model("unused"), McpToolRegistry::empty(), definitions)?;
    fixture.write_persona("allowing", ALLOWING_PERSONA)?;
    let mut facts = fixture.runtime.bus_handle().facts().subscribe();

    // -- Exec
    fixture
        .runtime
        .switch_agent("allowing")
        .await
        .map_err(|e| format!("the switch must not error: {e}"))?;

    // -- Check
    let rows = published_tool_rows(&mut facts);
    assert_eq!(
        rows.len(),
        1,
        "the switch publishes one tool permission fact"
    );
    assert_eq!(
        rows[0],
        vec![
            ToolPermissionRow {
                name: "read".to_string(),
                action: ToolPermissionAction::Allow,
                visible: true,
            },
            ToolPermissionRow {
                name: "bash".to_string(),
                action: ToolPermissionAction::Allow,
                visible: true,
            },
            ToolPermissionRow {
                name: "write".to_string(),
                action: ToolPermissionAction::Deny,
                visible: false,
            },
        ],
        "the fact carries the rows the persona overlay produces"
    );
    assert_eq!(
        rows[0],
        fixture.runtime.tool_permission_snapshot(),
        "the fact carries the current snapshot rows"
    );
    Ok(())
}

/// WHEN the publish helper runs twice over the same state, THEN the rows each
/// publication carries SHALL be equal: the helper reads the snapshot afresh each
/// call and holds no state of its own.
#[tokio::test]
async fn test_tool_fact_rows_pure_across_publishes() -> Result<()> {
    // -- Setup & Fixtures
    let definitions = vec![
        tool_definition_named("read")?,
        tool_definition_named("bash")?,
    ];
    let fixture =
        make_runtime_with_mcp(text_model("unused"), McpToolRegistry::empty(), definitions)?;
    let facts = fixture.runtime.bus_handle().facts().clone();
    let mut subscription = facts.subscribe();

    // -- Exec
    publish_tool_permissions(&fixture.runtime, &facts);
    publish_tool_permissions(&fixture.runtime, &facts);

    // -- Check
    let rows = published_tool_rows(&mut subscription);
    assert_eq!(rows.len(), 2, "each call publishes one fact");
    assert_eq!(
        rows[0], rows[1],
        "both publications carry the rows of the same state"
    );
    assert_eq!(
        rows[0],
        fixture.runtime.tool_permission_snapshot(),
        "the rows are the current snapshot rows"
    );
    Ok(())
}

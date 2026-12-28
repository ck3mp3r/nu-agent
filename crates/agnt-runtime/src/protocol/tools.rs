//! The tool permission snapshot contract: the active persona's tool catalog as
//! the rows a Tools panel shows.

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use serde_json::Map as JsonMap;

use crate::tools::authz::{PermissionAction, PermissionsConfig};
use crate::tools::handler::McpToolRegistry;
use crate::types::ToolDefinition;

// region:    --- Types

/// Runtime capability that reads the active persona's tool catalog as panel
/// rows.
///
/// The read is state-only, so a caller can take it on every panel open and see
/// the catalog the effective permissions and the MCP registry describe now.
pub trait ToolPermissionSnapshot {
    /// The catalog's actionable tools, one kernel row each.
    ///
    /// Defaults to an empty catalog for runtimes that hold no tool catalog.
    fn tool_permission_snapshot(&self) -> Vec<ToolPermissionRow> {
        Vec::new()
    }
}

// endregion: --- Types

// region:    --- Functions

/// The catalog's actionable tools as panel rows, in catalog order.
///
/// This is the one runtime-to-kernel conversion: a tool the MCP registry
/// registers but does not serve — its server is disabled or failed — has no
/// row at all, and every remaining tool carries the action the effective
/// permissions evaluate and the visibility they derive from it.
pub(crate) fn tool_permission_rows(
    tool_definitions: &[ToolDefinition],
    mcp_registry: &McpToolRegistry,
    permissions: &PermissionsConfig,
) -> Vec<ToolPermissionRow> {
    tool_definitions
        .iter()
        .filter(|tool| is_served(tool.name.as_str(), mcp_registry))
        .map(|tool| {
            let decision = permissions.evaluate(tool.name.as_str(), &JsonMap::new());
            ToolPermissionRow {
                name: tool.name.as_str().to_string(),
                action: permission_action(decision.action),
                visible: permissions.is_tool_visible(tool.name.as_str()),
            }
        })
        .collect()
}

// endregion: --- Functions

// region:    --- Support

/// Whether `tool_name` is actionable: a tool no MCP server owns is always
/// served, and an MCP tool only while its registry serves it.
fn is_served(tool_name: &str, mcp_registry: &McpToolRegistry) -> bool {
    !mcp_registry.is_registered(tool_name) || mcp_registry.contains(tool_name)
}

/// The kernel action the runtime action maps onto.
fn permission_action(action: PermissionAction) -> ToolPermissionAction {
    match action {
        PermissionAction::Allow => ToolPermissionAction::Allow,
        PermissionAction::Ask => ToolPermissionAction::Ask,
        PermissionAction::Deny => ToolPermissionAction::Deny,
    }
}

// endregion: --- Support

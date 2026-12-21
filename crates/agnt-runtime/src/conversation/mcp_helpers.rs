use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::{
    config::McpServerConfig,
    runtime::{McpRuntime, McpServerLifecycle},
};
use crate::types::{EmptyToolName, ToolAnnotations, ToolDefinition, ToolName};

fn mcp_tool_definition_from_discovered(
    tool: &crate::tools::mcp::client::McpToolDefinition,
) -> Result<ToolDefinition, EmptyToolName> {
    Ok(ToolDefinition {
        annotations: ToolAnnotations::default(),
        name: ToolName::new(tool.name.clone())?,
        description: tool
            .description
            .clone()
            .unwrap_or_else(|| format!("MCP tool from server '{}'", tool.server)),
        parameters: tool.parameters.clone().unwrap_or_else(|| {
            serde_json::json!({
                "type": "object",
                "properties": {
                    "args": {
                        "type": "array",
                        "items": {}
                    }
                },
                "required": ["args"]
            })
        }),
    })
}

pub(super) fn merge_new_mcp_tools_into_runtime(
    tool_definitions: &mut Vec<ToolDefinition>,
    mcp_registry: &mut McpToolRegistry,
    discovered_tools: &[crate::tools::mcp::client::McpToolDefinition],
) -> Result<(), String> {
    log::debug!(
        "merge_new_mcp_tools: discovered={} existing={}",
        discovered_tools.len(),
        tool_definitions.len()
    );
    if discovered_tools.is_empty() {
        return Ok(());
    }

    mcp_registry.register_tools(discovered_tools.to_vec())?;

    let known_names = tool_definitions
        .iter()
        .map(|tool| tool.name.clone())
        .collect::<std::collections::HashSet<_>>();

    for tool in discovered_tools {
        if !known_names.contains(tool.name.as_str()) {
            log::debug!("New MCP tool added: {}", tool.name);
            tool_definitions
                .push(mcp_tool_definition_from_discovered(tool).map_err(|e| e.to_string())?);
        }
    }

    Ok(())
}

pub(super) fn stage_enabled_mcp_runtime_state(
    current_tool_definitions: &[ToolDefinition],
    current_registry: &McpToolRegistry,
    server_names: &[&str],
    discovered_tools: &[crate::tools::mcp::client::McpToolDefinition],
) -> Result<(Vec<ToolDefinition>, McpToolRegistry), String> {
    log::debug!(
        "stage_enabled_mcp_runtime_state: servers={server_names:?} discovered={}",
        discovered_tools.len()
    );
    let mut staged_tool_definitions = current_tool_definitions.to_vec();
    let mut staged_registry = current_registry.clone();

    merge_new_mcp_tools_into_runtime(
        &mut staged_tool_definitions,
        &mut staged_registry,
        discovered_tools,
    )?;
    for server_name in server_names {
        staged_registry.set_server_enabled(server_name, true)?;
    }

    Ok((staged_tool_definitions, staged_registry))
}

pub(super) fn rebuild_mcp_lifecycle_projection(
    mcp_runtime: Option<&McpRuntime>,
    mcp_server_configs: &[McpServerConfig],
    mcp_registry: &McpToolRegistry,
    tool_definitions: &[ToolDefinition],
    failures: &std::collections::BTreeMap<String, String>,
) -> Vec<McpServerLifecycle> {
    let visible_names_by_server = tool_definitions
        .iter()
        .filter(|tool| mcp_registry.contains(tool.name.as_str()))
        .filter_map(|tool| {
            mcp_registry
                .server_name_for(tool.name.as_str())
                .map(|server| (server.to_string(), tool.name.to_string()))
        })
        .fold(
            std::collections::HashMap::<String, Vec<String>>::new(),
            |mut acc, (server, tool)| {
                acc.entry(server).or_default().push(tool);
                acc
            },
        );

    let projected_runtime_config: Vec<McpServerConfig> = mcp_server_configs
        .iter()
        .map(|server| McpServerConfig {
            enabled: mcp_registry.is_server_enabled(&server.name),
            ..server.clone()
        })
        .collect();

    if let Some(runtime) = mcp_runtime {
        runtime
            .lifecycle_projection(&projected_runtime_config)
            .into_iter()
            .map(|mut lifecycle| {
                lifecycle.visible_tool_names =
                    visible_tool_names(&visible_names_by_server, lifecycle.name.as_str());
                lifecycle.failure_reason = lifecycle.failure_reason(failures);
                lifecycle
            })
            .collect()
    } else {
        let mut projection = projected_runtime_config
            .iter()
            .map(|server| {
                let mut lifecycle = McpServerLifecycle {
                    name: server.name.clone(),
                    configured: true,
                    enabled: server.enabled,
                    connected: false,
                    connecting: false,
                    visible_tool_names: visible_tool_names(
                        &visible_names_by_server,
                        server.name.as_str(),
                    ),
                    failure_reason: None,
                };
                lifecycle.failure_reason = lifecycle.failure_reason(failures);
                lifecycle
            })
            .collect::<Vec<_>>();
        projection.sort_by(|a, b| a.name.cmp(&b.name));
        projection
    }
}

/// The tools one server makes visible: sorted and deduplicated, because the
/// registry can hand the same callable name back twice and a row that listed it
/// twice would count it twice.
fn visible_tool_names(
    visible_names_by_server: &std::collections::HashMap<String, Vec<String>>,
    server_name: &str,
) -> Vec<String> {
    let mut names = visible_names_by_server
        .get(server_name)
        .cloned()
        .unwrap_or_default();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
#[path = "../../test/conversation/mcp_helpers.rs"]
mod mcp_helpers_test;

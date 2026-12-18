use super::McpToolRegistry;
use crate::tools::authz::PermissionsConfig;
use crate::types::ToolDefinition;

/// The model's tool surface: which of a run's definitions it may pick from.
pub(crate) trait LlmVisibleTools {
    /// The definitions this run offers the model.
    fn llm_visible(
        &self,
        mcp_registry: &McpToolRegistry,
        permissions: &PermissionsConfig,
    ) -> Vec<ToolDefinition>;
}

impl LlmVisibleTools for [ToolDefinition] {
    fn llm_visible(
        &self,
        mcp_registry: &McpToolRegistry,
        permissions: &PermissionsConfig,
    ) -> Vec<ToolDefinition> {
        let result: Vec<_> = self
            .iter()
            .filter(|tool| {
                if !permissions.is_tool_visible(&tool.name) {
                    return false;
                }
                if mcp_registry.is_registered(tool.name.as_str()) {
                    mcp_registry.contains(tool.name.as_str())
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        log::debug!("llm_visible: total={} visible={}", self.len(), result.len());
        result
    }
}

#[cfg(test)]
#[path = "../../../test/tools/handler/dispatch.rs"]
mod dispatch_test;

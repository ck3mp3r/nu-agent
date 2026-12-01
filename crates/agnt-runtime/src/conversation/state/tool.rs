use std::sync::Arc;

use super::super::managers::ToolManager;
use crate::tools::authz::PermissionsConfig;
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::{self, McpToolRegistry};
use crate::types::ToolDefinition;

pub struct ToolState {
    tool_definitions: Vec<ToolDefinition>,
    baseline_tool_definitions: Vec<ToolDefinition>,
    closure_registry: ClosureRegistry,
}

impl ToolState {
    pub fn new(
        tool_definitions: Vec<ToolDefinition>,
        baseline_tool_definitions: Vec<ToolDefinition>,
        closure_registry: ClosureRegistry,
    ) -> Self {
        Self {
            tool_definitions,
            baseline_tool_definitions,
            closure_registry,
        }
    }

    pub fn closure_registry(&self) -> &ClosureRegistry {
        &self.closure_registry
    }

    pub fn tool_definitions(&self) -> &[ToolDefinition] {
        &self.tool_definitions
    }

    pub fn tool_definitions_mut(&mut self) -> &mut Vec<ToolDefinition> {
        &mut self.tool_definitions
    }

    pub fn reset_to_baseline(&mut self) {
        self.tool_definitions = self.baseline_tool_definitions.clone();
    }

    /// Adopt every `registered` definition the catalog does not carry yet.
    ///
    /// The tool server holds what the session registered; the catalog is the set
    /// the turn dispatches on. A plugin registers its tools into the server while
    /// it loads, so this is how a plugin's tools reach the catalog — and the
    /// baseline, so an agent switch keeps them. A definition the catalog already
    /// carries is left where it is, so a session that registered nothing new keeps
    /// the catalog it was built with.
    fn adopt_registered(&mut self, registered: &[Arc<ToolDefinition>]) {
        for definition in registered {
            if self
                .tool_definitions
                .iter()
                .any(|known| known.name == definition.name)
            {
                continue;
            }
            let definition = (**definition).clone();
            self.tool_definitions.push(definition.clone());
            self.baseline_tool_definitions.push(definition);
        }
    }

    pub fn active_definitions(
        &self,
        mcp_registry: &McpToolRegistry,
        permissions: &PermissionsConfig,
    ) -> Vec<ToolDefinition> {
        handler::llm_visible_tool_definitions(&self.tool_definitions, mcp_registry, permissions)
    }
}

impl ToolManager for ToolState {
    fn tool_definitions(&self) -> &[ToolDefinition] {
        &self.tool_definitions
    }

    fn closure_registry(&self) -> &ClosureRegistry {
        &self.closure_registry
    }

    fn tool_definitions_mut(&mut self) -> &mut Vec<ToolDefinition> {
        &mut self.tool_definitions
    }

    fn reset_to_baseline(&mut self) {
        self.reset_to_baseline()
    }

    fn adopt_registered(&mut self, registered: &[Arc<ToolDefinition>]) {
        self.adopt_registered(registered)
    }

    fn active_definitions(
        &self,
        mcp_registry: &McpToolRegistry,
        permissions: &PermissionsConfig,
    ) -> Vec<ToolDefinition> {
        self.active_definitions(mcp_registry, permissions)
    }
}

#[cfg(test)]
#[path = "../../../test/conversation/state/tool.rs"]
mod namespaced_mcp_test;

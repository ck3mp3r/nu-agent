use crate::tools::limits::truncate_tool_output;
use crate::types::{EmptyToolName, ToolDefinition, ToolName};
use rig::tool::{DynamicTool, ToolExecutionError, ToolOutput};
use std::sync::Arc;

use crate::tools::closure::{ClosureMetadata, ClosureRegistry, ClosureToolSpec};
use crate::tools::executor::ToolExecutor;
use crate::tools::handler::ExecutionErrorFromKind;

/// Adapts one registered script tool to rig's DynamicTool interface.
///
/// This adapter bridges our script-tool closures with rig's dynamic tool system.
/// It carries the tool's neutral definition and calls its evaluator by name, so
/// no engine value rides the adapter.
pub struct ClosureToolAdapter {
    name: String,
    definition: ToolDefinition,
    executor: Arc<ToolExecutor>,
    max_tool_result_bytes: usize,
}

impl ClosureToolAdapter {
    /// Create a new adapter for one registered script tool.
    ///
    /// # Arguments
    ///
    /// * `name` - The tool name to expose to rig
    /// * `metadata` - The tool's pre-resolved parameters
    /// * `executor` - The ToolExecutor for running the tool
    /// * `max_tool_result_bytes` - Maximum bytes before truncation (0 = disabled)
    ///
    /// # Errors
    ///
    /// Returns [`EmptyToolName`] when `name` is empty.
    pub fn new(
        name: String,
        metadata: &ClosureMetadata,
        executor: Arc<ToolExecutor>,
        max_tool_result_bytes: usize,
    ) -> Result<Self, EmptyToolName> {
        let definition = ToolDefinition::try_from(ClosureToolSpec::new(
            name.as_str(),
            metadata.params.as_slice(),
            None,
        ))?;

        Ok(Self {
            name,
            definition,
            executor,
            max_tool_result_bytes,
        })
    }

    /// Convert this adapter into a DynamicTool for registration with rig.
    ///
    /// # Errors
    ///
    /// Returns [`EmptyToolName`] when the adapter's name is empty.
    pub(crate) fn into_dynamic_tool(self) -> Result<DynamicTool, EmptyToolName> {
        let name = ToolName::new(self.name.clone())?;
        let description = self.definition.description.clone();
        let parameters = self.definition.parameters.clone();
        let tool_name = self.name;
        let executor = self.executor;
        let max_tool_result_bytes = self.max_tool_result_bytes;

        Ok(DynamicTool::new(
            name,
            description,
            parameters,
            move |args| {
                let tool_name = tool_name.clone();
                let executor = executor.clone();
                Box::pin(async move {
                    // Parse JSON arguments to serde_json::Value
                    let args_json: serde_json::Value =
                        serde_json::from_value(args).map_err(|e| {
                            ToolExecutionError::invalid_args(format!("Invalid JSON: {e}"))
                        })?;

                    // Execute the tool via ToolExecutor
                    let result_json = executor
                        .invoke_tool(&tool_name, &args_json)
                        .await
                        .map_err(|e| ToolExecutionError::for_kind(e.kind, e.message))?;

                    // Serialize to string and cap output size before returning to rig.
                    let result_str = serde_json::to_string(&result_json).map_err(|e| {
                        ToolExecutionError::other(format!("JSON serialization failed: {e}"))
                    })?;
                    Ok(ToolOutput::text(truncate_tool_output(
                        result_str,
                        max_tool_result_bytes,
                    )))
                })
            },
        ))
    }
}

/// Convert all registered script tools to DynamicTool instances.
///
/// This function creates a DynamicTool for each tool in the registry,
/// allowing them to be registered with rig's ToolServer.
///
/// # Arguments
///
/// * `registry` - The closure registry holding every tool's neutral metadata
/// * `executor` - The ToolExecutor for running the tools
/// * `max_tool_result_bytes` - Maximum bytes before truncation (0 = disabled)
///
/// # Returns
///
/// A vector of DynamicTool instances, one for each tool in the registry.
/// These can be passed directly to ToolServerHandle::add_dynamic_tool().
///
/// # Errors
///
/// Returns [`EmptyToolName`] when a tool name is empty.
pub fn adapt_closures(
    registry: &ClosureRegistry,
    executor: Arc<ToolExecutor>,
    max_tool_result_bytes: usize,
) -> Result<Vec<DynamicTool>, EmptyToolName> {
    registry
        .names()
        .filter_map(|name| {
            let metadata = registry.get(name)?;
            Some(ClosureToolAdapter::new(
                name.clone(),
                metadata,
                executor.clone(),
                max_tool_result_bytes,
            ))
        })
        .map(|adapter| adapter.and_then(ClosureToolAdapter::into_dynamic_tool))
        .collect()
}

#[cfg(test)]
#[path = "../../../test/hook/adapter/closure.rs"]
mod closure_adapter_test;

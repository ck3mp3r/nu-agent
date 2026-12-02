//! `FilteredToolProxy` — a proxy tool that forwards `call` to an existing
//! `ToolServerHandle` while providing a pre-filtered `ToolDefinition`.

use crate::bus::Bus;
use crate::types::{ToolDefinition, ToolName};
use rig::tool::{DynamicTool, ToolExecutionError, ToolOutput, ToolResult};

/// A proxy tool that forwards `call` to an existing `ToolServerHandle`
/// while providing a pre-filtered `ToolDefinition`.
///
/// This allows the agent builder to use `.tools()` (which controls what
/// the LLM sees) while dispatching execution through the original shared
/// tool server (which has all registered tool implementations).
pub(crate) struct FilteredToolProxy {
    pub(crate) tool_name: ToolName,
    pub(crate) tool_definition: ToolDefinition,
    pub(crate) handle: rig::tool::server::ToolServerHandle,
    pub(crate) bus: Bus,
}

impl FilteredToolProxy {
    /// Convert this proxy into a DynamicTool for registration with rig.
    pub(crate) fn into_dynamic_tool(self) -> DynamicTool {
        let name = self.tool_name.clone();
        let description = self.tool_definition.description.clone();
        let parameters = self.tool_definition.parameters.clone();
        let handle = self.handle;
        let bus = self.bus;

        let tool_name_for_closure = name.clone();
        DynamicTool::new_with_context(name, description, parameters, move |context, args| {
            let handle = handle.clone();
            let bus = bus.clone();
            let tool_name = tool_name_for_closure.clone();
            Box::pin(async move {
                // Serialize args back to string for the handle.execute call
                let args_str = serde_json::to_string(&args).unwrap_or_else(|_| "{}".to_string());
                let toolset = handle.toolset();
                let mut cancel_rx = bus.cancel().subscribe();
                // The stop owns this branch: on a cancel the tool call's future
                // is dropped where it stands. What that drop abandons is the
                // result await — the permission gate's own task keeps waiting
                // and settles the gate itself, so no card is left open by a
                // race that this select wins.
                tokio::select! {
                    result = toolset.execute(&tool_name, args_str, context) => {
                        map_tool_result(&result)
                    }
                    Ok(_) = cancel_rx.recv() => {
                        Err(ToolExecutionError::cancelled("tool call cancelled"))
                    }
                }
            })
        })
    }
}

// region:    --- Support

/// Map a canonical `ToolResult` to the dynamic-tool call outcome.
///
/// Successful results pass their output through unchanged, failed results
/// surface the structured execution error, refusals surface the structured
/// refusal error, and skipped results synthesize a refusal-classified error
/// whose model feedback is the exact marker `"[refused]"`. Every non-success
/// disposition stays failure-shaped, so downstream structural checks (e.g.
/// the hook's `is_success()`) never classify a refusal as success.
fn map_tool_result(result: &ToolResult) -> Result<ToolOutput, ToolExecutionError> {
    if result.is_success() {
        Ok(result.output().clone())
    } else if let Some(error) = result.error() {
        Err(error.clone())
    } else if let Some(refusal) = result.refusal() {
        Err(refusal.clone())
    } else {
        Err(ToolExecutionError::refused("[refused]"))
    }
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/conversation/turn/proxy.rs"]
mod proxy_test;

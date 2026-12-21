use rig::tool::{ToolExecutionError, ToolOutput};

use crate::tools::limits::{truncate_tool_output, truncate_tool_output_blocks};
use crate::types::ToolResultContent;

pub use agnt_kernel::{ErrorRecord, ToolErrorKind, ToolSource};

// region:    --- Types

/// The rig error a failure record becomes.
///
/// One home for the routing: the record's kind selects the rig constructor
/// through the kernel→rig table, the record's sentence is the rig message, and a
/// structured payload rides the rig model-output face instead of joining the
/// sentence. A local trait on a foreign type — the orphan rule leaves this the
/// only place the mapping can stand — kept crate-private: every seam that fails
/// a tool call inside this crate routes through it.
pub(crate) trait IntoExecutionError {
    /// The rig error this record becomes, its payload truncated to
    /// `model_output_budget` bytes.
    fn into_execution_error(
        self,
        model_output_budget: usize,
    ) -> Result<ToolExecutionError, ToolExecutionError>;
}

/// The rig error a handler error kind becomes, so downstream retry and refusal
/// policy sees the real classification instead of a flat provider failure.
///
/// A local trait on a foreign type: rig owns `ToolExecutionError`, so the
/// constructor can only stand as a trait associated function. Kept crate-private
/// for the same reason as the record mapping beside it — every seam that fails a
/// tool call inside this crate routes through it.
pub(crate) trait ExecutionErrorFromKind {
    /// The rig error `kind` becomes; `message` is its sentence, verbatim.
    fn for_kind(kind: ToolErrorKind, message: String) -> ToolExecutionError;
}

// endregion: --- Types

// region:    --- ExecutionErrorFromKind

impl ExecutionErrorFromKind for ToolExecutionError {
    fn for_kind(kind: ToolErrorKind, message: String) -> Self {
        match kind {
            ToolErrorKind::InvalidArgs => ToolExecutionError::invalid_args(message),
            ToolErrorKind::Timeout => ToolExecutionError::timeout(message),
            ToolErrorKind::PermissionDenied => ToolExecutionError::permission_denied(message),
            ToolErrorKind::Network => ToolExecutionError::network(message),
            ToolErrorKind::NotFound
            | ToolErrorKind::RateLimited
            | ToolErrorKind::Provider
            | ToolErrorKind::Other
            | ToolErrorKind::ToolResultError
            | ToolErrorKind::Denied => ToolExecutionError::other(message),
            // rig carries no not-run kind: `cancelled` is its kind for a run that
            // stopped before producing a result, and the one the transcript's
            // not-run class reads.
            ToolErrorKind::Cancelled => ToolExecutionError::cancelled(message),
        }
    }
}

// endregion: --- ExecutionErrorFromKind

// region:    --- IntoExecutionError

impl IntoExecutionError for ErrorRecord {
    fn into_execution_error(
        self,
        model_output_budget: usize,
    ) -> Result<ToolExecutionError, ToolExecutionError> {
        let Self {
            kind,
            message,
            details,
        } = self;
        // A record with no payload states its sentence alone: nothing is
        // serialized, so the budget is never read.
        let Some(details) = details else {
            return Ok(ToolExecutionError::for_kind(kind, message));
        };
        // A list of strings is already the model's face: one text block per
        // element, in order, truncated as blocks. The `nu` tool builds this
        // shape so a failed command shows its streams as plain text.
        if let Some(blocks) = text_blocks(&details) {
            let output = truncate_tool_output_blocks(&blocks, model_output_budget)?;
            return Ok(ToolExecutionError::for_kind(kind, message).with_model_output(output));
        }
        let payload = serde_json::to_string(&details).map_err(|error| {
            ToolExecutionError::other(format!("JSON serialization failed: {error}"))
        })?;
        let truncated = truncate_tool_output(payload, model_output_budget);
        Ok(ToolExecutionError::for_kind(kind, message)
            .with_model_output(ToolOutput::text(truncated)))
    }
}

// endregion: --- IntoExecutionError

#[derive(Debug, Clone, Default)]
pub struct McpToolRegistry {
    names: std::collections::HashSet<String>,
    raw_name_by_exposed_name: std::collections::HashMap<String, String>,
    server_by_exposed_name: std::collections::HashMap<String, String>,
    enabled_servers: std::sync::Arc<std::sync::RwLock<std::collections::HashSet<String>>>,
}

impl McpToolRegistry {
    pub(crate) fn empty() -> Self {
        Self {
            names: std::collections::HashSet::new(),
            raw_name_by_exposed_name: std::collections::HashMap::new(),
            server_by_exposed_name: std::collections::HashMap::new(),
            enabled_servers: std::sync::Arc::new(std::sync::RwLock::new(
                std::collections::HashSet::new(),
            )),
        }
    }

    pub(crate) fn from_tools<I>(tools: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = crate::tools::mcp::client::McpToolDefinition>,
    {
        let mut names = std::collections::HashSet::new();
        let mut raw_name_by_exposed_name = std::collections::HashMap::new();
        let mut server_by_exposed_name = std::collections::HashMap::new();
        let mut enabled_servers = std::collections::HashSet::new();

        for tool in tools {
            let exposed_name = tool.name;
            let raw_name = tool.raw_name;
            let server_name = tool.server;
            if !names.insert(exposed_name.clone()) {
                return Err(format!(
                    "duplicate exposed MCP tool name '{}' while building MCP registry",
                    exposed_name
                ));
            }
            raw_name_by_exposed_name.insert(exposed_name.clone(), raw_name.clone());
            server_by_exposed_name.insert(exposed_name, server_name.clone());
            enabled_servers.insert(server_name);
        }

        Ok(Self {
            names,
            raw_name_by_exposed_name,
            server_by_exposed_name,
            enabled_servers: std::sync::Arc::new(std::sync::RwLock::new(enabled_servers)),
        })
    }

    pub fn register_tools<I>(&mut self, tools: I) -> Result<(), String>
    where
        I: IntoIterator<Item = crate::tools::mcp::client::McpToolDefinition>,
    {
        #[derive(Debug)]
        struct PendingTool {
            exposed_name: String,
            raw_name: String,
            server_name: String,
            is_new_mapping: bool,
        }

        let mut enabled_servers = self
            .enabled_servers
            .write()
            .map_err(|_| "MCP enabled-server state lock poisoned".to_string())?;

        let mut pending_tools: Vec<PendingTool> = Vec::new();
        let mut incoming_seen: std::collections::HashMap<String, (String, String)> =
            std::collections::HashMap::new();
        let mut pending_new_mappings: std::collections::HashSet<String> =
            std::collections::HashSet::new();

        for tool in tools {
            let exposed_name = tool.name;
            let raw_name = tool.raw_name;
            let server_name = tool.server;
            let is_new_mapping = !self.raw_name_by_exposed_name.contains_key(&exposed_name)
                && pending_new_mappings.insert(exposed_name.clone());

            if let Some((seen_raw, seen_server)) = incoming_seen.get(&exposed_name) {
                if seen_raw != &raw_name {
                    return Err(format!(
                        "conflicting raw MCP tool mapping for '{}': existing='{}' new='{}'",
                        exposed_name, seen_raw, raw_name
                    ));
                }

                if seen_server != &server_name {
                    return Err(format!(
                        "conflicting MCP tool owner for '{}': existing='{}' new='{}'",
                        exposed_name, seen_server, server_name
                    ));
                }
            } else {
                incoming_seen.insert(
                    exposed_name.clone(),
                    (raw_name.clone(), server_name.clone()),
                );
            }

            if let Some(existing_raw) = self.raw_name_by_exposed_name.get(&exposed_name) {
                if existing_raw != &raw_name {
                    return Err(format!(
                        "conflicting raw MCP tool mapping for '{}': existing='{}' new='{}'",
                        exposed_name, existing_raw, raw_name
                    ));
                }

                if let Some(existing_server) = self.server_by_exposed_name.get(&exposed_name)
                    && existing_server != &server_name
                {
                    return Err(format!(
                        "conflicting MCP tool owner for '{}': existing='{}' new='{}'",
                        exposed_name, existing_server, server_name
                    ));
                }
            }

            pending_tools.push(PendingTool {
                exposed_name,
                raw_name,
                server_name,
                is_new_mapping,
            });
        }

        let new_count = pending_tools.iter().filter(|p| p.is_new_mapping).count();
        log::debug!(
            "McpToolRegistry.register_tools: count={} new={new_count}",
            pending_tools.len()
        );

        for pending in pending_tools {
            if pending.is_new_mapping {
                self.names.insert(pending.exposed_name.clone());
                self.raw_name_by_exposed_name
                    .insert(pending.exposed_name.clone(), pending.raw_name.clone());
                self.server_by_exposed_name
                    .insert(pending.exposed_name.clone(), pending.server_name.clone());
            }

            enabled_servers.insert(pending.server_name);
        }

        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(name) && self.is_tool_enabled(name)
    }

    pub fn is_registered(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub fn raw_name_for(&self, exposed_name: &str) -> Option<&str> {
        self.raw_name_by_exposed_name
            .get(exposed_name)
            .map(String::as_str)
    }

    pub fn server_name_for(&self, exposed_name: &str) -> Option<&str> {
        self.server_by_exposed_name
            .get(exposed_name)
            .map(String::as_str)
    }

    pub fn is_tool_enabled(&self, exposed_name: &str) -> bool {
        let Some(server_name) = self.server_by_exposed_name.get(exposed_name) else {
            return false;
        };

        self.enabled_servers
            .read()
            .map(|servers| servers.contains(server_name))
            .unwrap_or(false)
    }

    pub fn set_server_enabled(&self, server_name: &str, enabled: bool) -> Result<(), String> {
        log::debug!("McpToolRegistry.set_server_enabled: server={server_name} enabled={enabled}");
        let mut servers = self
            .enabled_servers
            .write()
            .map_err(|_| "MCP enabled-server state lock poisoned".to_string())?;

        if enabled {
            servers.insert(server_name.to_string());
        } else {
            servers.remove(server_name);
        }

        Ok(())
    }

    pub fn is_server_enabled(&self, server_name: &str) -> bool {
        self.enabled_servers
            .read()
            .map(|servers| servers.contains(server_name))
            .unwrap_or(false)
    }
}

// region:    --- Support

/// One text block per element when the payload is a non-empty JSON array whose
/// every element is a string; `None` for any other shape, which keeps the JSON
/// serialization path.
fn text_blocks(details: &serde_json::Value) -> Option<Vec<ToolResultContent>> {
    let blocks: Vec<ToolResultContent> = details
        .as_array()?
        .iter()
        .map(|element| element.as_str().map(ToolResultContent::text))
        .collect::<Option<Vec<_>>>()?;
    (!blocks.is_empty()).then_some(blocks)
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/tools/handler/types.rs"]
mod tests;

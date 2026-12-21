//! The MCP runtime: the server lifecycle the surface shows, the transport arms
//! that connect servers, and the stdio/HTTP helpers those arms share.

use crate::tools::mcp::{client::McpToolDefinition, namespaced::NamespacedClientHandler};

// region:    --- Modules

mod connect;
mod connect_background;
mod failure;
mod http;
mod servers;
mod state;
mod stdio;

pub(crate) use connect::failed_connect_batch;
pub(crate) use connect::{CONNECT_DEADLINE, connect_servers};
pub use connect_background::settle_mcp_connect;
pub(crate) use connect_background::spawn_mcp_connect;
pub(crate) use failure::collapse_failure_reason;
pub(crate) use servers::connecting_projection;

#[cfg(test)]
pub(crate) use http::build_http_transport_config;
#[cfg(test)]
pub(crate) use servers::{
    compose_exposed_tool_name, register_exposed_name, select_enabled_servers,
    validate_raw_tool_name,
};
#[cfg(test)]
pub(crate) use stdio::{merged_stdio_env_with_pwd, resolve_caller_cwd, resolve_stdio_cwd};

// endregion: --- Modules

pub struct McpRuntime {
    sessions: Vec<McpSessionHandle>,
    connected_servers: std::collections::BTreeSet<String>,
    discovered_tools: Vec<McpToolDefinition>,
    /// The servers whose connect failed, with the reason each one gave:
    /// one collapsed row per server, ready for the surface to show.
    failures: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerLifecycle {
    pub name: String,
    pub configured: bool,
    pub enabled: bool,
    pub connected: bool,
    /// The server's connect is in flight: enabled, no outcome yet. A row that
    /// carries it is neither up nor failed, and its outcome replaces it.
    pub connecting: bool,
    /// The tools this server makes visible to the model, by their callable
    /// names, sorted and deduplicated. The count a surface shows is this list's
    /// length: one fact, so a row's column and its details cannot disagree.
    pub visible_tool_names: Vec<String>,
    /// Why this server is not up, when its last connect failed: one collapsed
    /// row. The full text stays in the log.
    pub failure_reason: Option<String>,
}

impl McpServerLifecycle {
    /// How many tools this server makes visible to the model.
    pub fn visible_tool_count(&self) -> usize {
        self.visible_tool_names.len()
    }

    /// The reason this server carries: only an enabled server that is not up can
    /// have failed, so a disabled or connected row shows no reason even when one
    /// was recorded for it before.
    pub(crate) fn failure_reason(
        &self,
        failures: &std::collections::BTreeMap<String, String>,
    ) -> Option<String> {
        if !self.enabled || self.connected {
            return None;
        }
        failures.get(self.name.as_str()).cloned()
    }
}

pub(crate) enum McpSessionHandle {
    Rmcp {
        _service: rmcp::service::RunningService<rmcp::service::RoleClient, NamespacedClientHandler>,
    },
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../../../test/tools/mcp/runtime.rs"]
mod runtime_test;

// endregion: --- Tests

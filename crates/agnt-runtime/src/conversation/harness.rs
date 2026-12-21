//! The shared assembly prelude: the middle every composition root runs before
//! it composes a session.

use std::path::PathBuf;
use std::sync::Arc;

use crate::config::vault::Vault;
use crate::config::{AgentsConfig, Config, defaults};
use crate::protocol::agents::load_agents_chain_for_cwd;
use crate::protocol::skills::render_available_skills_preamble;
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::client::McpToolDefinition;
use crate::tools::mcp::config::McpServerConfig;
use crate::tools::mcp::runtime::{
    CONNECT_DEADLINE, McpRuntime, McpServerLifecycle, connect_servers, connecting_projection,
    spawn_mcp_connect,
};
use crate::types::{ToolDefinition, ToolServer, ToolServerHandle};

use super::builder::{ToolAssembly, assemble_tool_definitions};

// region:    --- Types

/// The shared assembly middle of a composition root.
///
/// The four roots — the CLI's local and A2A entries, the plugin binary and ACP —
/// create one harness before they assemble a session. It owns the one tool
/// server every tool registers into, the tool-result byte budget the config
/// resolves to, and the assembly steps the four share: the MCP registry path,
/// the tool definitions, and the cached preamble.
///
/// The session's signal bus is the root's own: the composition-root files are
/// the only ones that hold the whole bus.
pub struct Harness {
    tool_server_handle: ToolServerHandle,
    max_tool_result_bytes: usize,
    cwd: PathBuf,
    agents_dir: PathBuf,
}

/// The MCP state a session composes with, in the shape its root chose.
///
/// A deferred connect leaves its batch on `connect` and projects every
/// configured server as connecting. An eager connect has already run, so
/// `runtime` carries what the session attaches to and the registry holds the
/// tools the connect discovered.
pub struct HarnessMcp {
    /// The batch a deferred connect leaves on its channel; `None` when the root
    /// connected eagerly or the config lists no server.
    pub connect: Option<tokio::sync::mpsc::Receiver<McpRuntime>>,
    /// The runtime the session attaches to; `None` when the connect was deferred.
    pub runtime: Option<McpRuntime>,
    /// The registry the session's MCP tools dispatch through.
    pub registry: McpToolRegistry,
    /// The lifecycle rows the surface paints.
    pub lifecycle_projection: Vec<McpServerLifecycle>,
    /// The tools the connect discovered, as the assembly takes them.
    discovered_tools: Vec<McpToolDefinition>,
}

/// Why an eager MCP connect left no usable state.
///
/// The root spells the failure in its own error type: this carries the reason
/// the transport or the registry gave and nothing rendered.
pub enum McpConnectError {
    /// The connect itself failed: every configured server is down with the
    /// reason it gave.
    Connect(String),
    /// The discovered tools could not become the registry the session
    /// dispatches through.
    Registry(String),
}

// endregion: --- Types

// region:    --- Harness

impl Harness {
    /// Create the one tool server every tool registers into, and take the
    /// tool-result byte budget the config resolves to.
    pub fn new(config: &Config, cwd: PathBuf, agents_dir: PathBuf) -> Self {
        Self {
            tool_server_handle: ToolServer::new().run(),
            max_tool_result_bytes: config
                .max_tool_result_bytes
                .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES),
            cwd,
            agents_dir,
        }
    }

    /// The one tool server every tool registers into.
    pub fn tool_server_handle(&self) -> &ToolServerHandle {
        &self.tool_server_handle
    }

    /// The tool-result byte budget the config resolves to.
    pub fn max_tool_result_bytes(&self) -> usize {
        self.max_tool_result_bytes
    }

    /// Spawn the MCP connect off the startup path.
    ///
    /// The session composes with no MCP runtime, an empty registry and a
    /// projection that seeds every configured server as connecting; the batch
    /// rides out of here on its channel and joins the session before the first
    /// turn. No configured server means no spawn at all.
    pub fn defer_mcp(&self, servers: &[McpServerConfig], vault: Option<&Arc<Vault>>) -> HarnessMcp {
        let connect = spawn_mcp_connect(
            &self.tool_server_handle,
            servers,
            Some(self.cwd.as_path()),
            self.max_tool_result_bytes,
            vault,
        );
        HarnessMcp {
            connect,
            runtime: None,
            registry: McpToolRegistry::empty(),
            lifecycle_projection: connecting_projection(servers),
            discovered_tools: Vec::new(),
        }
    }

    /// Connect the configured MCP servers before the session composes.
    ///
    /// No configured server means no connect at all: the session carries no MCP
    /// runtime and the registry stays empty.
    pub async fn connect_mcp(
        &self,
        servers: &[McpServerConfig],
        vault: Option<&Arc<Vault>>,
    ) -> Result<HarnessMcp, McpConnectError> {
        let runtime = if servers.is_empty() {
            None
        } else {
            Some(
                connect_servers(
                    &self.tool_server_handle,
                    servers,
                    Some(self.cwd.as_path()),
                    self.max_tool_result_bytes,
                    vault,
                    CONNECT_DEADLINE,
                )
                .await
                .map_err(McpConnectError::Connect)?,
            )
        };
        let discovered_tools = runtime
            .as_ref()
            .map(|runtime| runtime.discovered_tools().to_vec())
            .unwrap_or_default();
        let lifecycle_projection = runtime
            .as_ref()
            .map(|runtime| runtime.lifecycle_projection(servers))
            .unwrap_or_default();
        let registry = McpToolRegistry::from_tools(discovered_tools.clone())
            .map_err(McpConnectError::Registry)?;
        Ok(HarnessMcp {
            connect: None,
            runtime,
            registry,
            lifecycle_projection,
            discovered_tools,
        })
    }

    /// Assemble the session's tool definitions from every source.
    ///
    /// `peer_tool_definitions` carries the definitions of the peer-facing tools
    /// the root registered on the tool server; the assembly only appends them.
    pub fn assemble(
        &self,
        mcp: &HarnessMcp,
        closure_registry: &ClosureRegistry,
        agents_config: &AgentsConfig,
        peer_tool_definitions: Vec<ToolDefinition>,
    ) -> Result<ToolAssembly, String> {
        assemble_tool_definitions(
            closure_registry,
            agents_config,
            &mcp.discovered_tools,
            &self.cwd,
            &self.agents_dir,
            peer_tool_definitions,
        )
        .map_err(|e| e.to_string())
    }

    /// Cache the preamble components once at startup — loaded once, reused every
    /// turn — and answer `(cached_agents_chain, cached_available_skills)`.
    ///
    /// The user-level `AGENTS.md` comes from the harness's agents directory, the
    /// resolved persona directory; the cwd and `HOME` candidates are unchanged.
    /// This is the one place the warnings an `AGENTS.md` load leaves are logged,
    /// so each one is logged once per startup whichever root runs.
    pub fn preamble_cache(&self) -> (Option<String>, Option<String>) {
        let loaded_agents_result = load_agents_chain_for_cwd(&self.cwd, Some(&self.agents_dir));

        for warning in &loaded_agents_result.warnings {
            log::warn!("AGENTS.md load warning: {}", warning);
        }

        let cached_available_skills = render_available_skills_preamble(&self.cwd);

        (loaded_agents_result.merged_chain, cached_available_skills)
    }
}

// endregion: --- Harness

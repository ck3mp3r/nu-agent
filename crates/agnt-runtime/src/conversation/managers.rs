//! Manager traits for the decomposed `AgentRuntime` components.
//!
//! Each trait captures the minimal interface that `AgentRuntime` method bodies
//! actually call — no phantom methods, no speculative surface area.
//!
//! All traits use static dispatch (generics with trait bounds) per AGENTS.md:
//! no `Box<dyn Trait>`, no `&dyn Trait`.

use crate::config::{Config, PluginConfig};
use crate::error::RuntimeError;
use crate::tools::authz::PermissionsConfig;
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;
use crate::types::ToolDefinition;

// region:    --- SessionManager

/// Manages conversation memory and session IDs.
///
/// `Sync` is required because `persist_turn_delta` is an async method taking
/// `&self`: its future holds `&TurnExecutor` across the bus `send().await`, and
/// `&TurnExecutor: Send` requires `TurnExecutor: Sync`. The executor holds
/// `&mut Self`, so that reduces to `Self: Sync`. `Send` alone is not enough:
/// `&mut T: Send` needs only `T: Send`, but `&mut T: Sync` needs `T: Sync`.
pub trait SessionManager: Sync {
    /// The concrete memory type backed by this manager.
    type Memory;

    /// The inner concrete memory backend wrapped by the compacting facade.
    type InnerMemory;

    /// Return a shared reference to the underlying memory.
    fn memory(&self) -> &Self::Memory;

    /// Return a mutable reference to the underlying memory.
    fn memory_mut(&mut self) -> &mut Self::Memory;

    /// Return a reference to the inner concrete memory backend (the `CachedMemory`
    /// held by the memory state). Used by callers that need the concrete
    /// `CachedMemory` API (store rewrites, marker writes, raw loads).
    fn inner_memory(&self) -> &Self::InnerMemory;

    /// The rig-memory store of `session_id`, made on first use and kept.
    fn rig_store(
        &self,
        session_id: &str,
    ) -> impl std::future::Future<
        Output = Result<std::sync::Arc<dyn rig_memory::Store>, crate::session::MemoryError>,
    > + Send;
}

// endregion: --- SessionManager

// region:    --- ProviderManager

/// Manages LLM provider client lifecycle: caching, model switching, config access.
pub trait ProviderManager {
    /// Return the current runtime config.
    fn provider_config(&self) -> &Config;

    /// Return a mutable reference to the current runtime config.
    fn provider_config_mut(&mut self) -> &mut Config;

    /// Ensure the cached client is up to date for the current config.
    /// Idempotent when the key is unchanged.
    fn ensure_client_cached(
        &mut self,
    ) -> impl std::future::Future<Output = Result<(), RuntimeError>> + Send;

    /// Discard the cached client so the next `ensure_client_cached` rebuilds it.
    fn invalidate_cache(&mut self);

    /// Switch to a different model spec, updating config and invalidating cache.
    /// Returns the new `"provider/model"` identity on success.
    fn switch_model(&mut self, model_spec: &str) -> Result<String, String>;

    /// Canonical constructor for the erased completion model, built from the
    /// bare model name. Ensures the client is cached for the current config first.
    fn build_dyn_model(
        &mut self,
    ) -> impl std::future::Future<
        Output = Result<rig::DynModel<rig::operation::Completion>, RuntimeError>,
    > + Send;

    /// The vendor the built wire reports, `None` before a build or after an
    /// invalidation.
    ///
    /// This is the name rig files the model's facts and spec under: a consumer
    /// that resolves a spec takes it before the config's own spelling.
    fn wire_vendor(&self) -> Option<&str>;

    /// Return the startup plugin config snapshot (used for model-switch resolution).
    fn startup_plugin_config(&self) -> Option<&PluginConfig>;

    /// Install a freshly read models cache into the startup snapshot, so the
    /// next model switch resolves and the next build prices against it.
    ///
    /// A no-op for a runtime that carries no startup snapshot.
    fn set_startup_models_cache(
        &mut self,
        _cache: Option<crate::config::models_cache::ModelsCache>,
    ) {
    }
}

// endregion: --- ProviderManager

// region:    --- ToolManager

/// Manages tool definitions and the closure registry.
pub trait ToolManager {
    /// Return every registered tool definition, before the MCP and permission
    /// filters.
    fn tool_definitions(&self) -> &[ToolDefinition];

    /// Return a reference to the closure registry.
    fn closure_registry(&self) -> &ClosureRegistry;

    /// Return a mutable reference to the raw tool definitions vector.
    fn tool_definitions_mut(&mut self) -> &mut Vec<ToolDefinition>;

    /// Revert tool definitions to the baseline set captured at startup.
    fn reset_to_baseline(&mut self);

    /// Adopt every `registered` definition the catalog does not carry yet.
    ///
    /// A plugin registers its tools into the tool server while it loads, after
    /// the catalog was assembled, so the session takes them in once the load has
    /// run.
    fn adopt_registered(&mut self, registered: &[std::sync::Arc<ToolDefinition>]);

    /// Return the LLM-visible tool definitions filtered by MCP registry and permissions.
    fn active_definitions(
        &self,
        mcp_registry: &McpToolRegistry,
        permissions: &PermissionsConfig,
    ) -> Vec<ToolDefinition>;
}

// endregion: --- ToolManager

// region:    --- PersonaManager

/// Manages agent persona: identity, preamble fragments, agent switching.
pub trait PersonaManager {
    /// Return the raw agent persona body text (system prompt override).
    fn agent_persona_body(&self) -> Option<&str>;

    /// Return the cached agents-chain preamble fragment.
    fn cached_agents_chain(&self) -> Option<&str>;

    /// Return the cached available-skills preamble fragment.
    fn cached_available_skills(&self) -> Option<&str>;

    /// Return the active agent identity string.
    fn agent_identity(&self) -> Option<&str>;

    /// Return the length of the agent persona body in bytes, if present.
    fn persona_body_len(&self) -> Option<usize>;

    /// Return the agent description string, if present.
    fn agent_description(&self) -> Option<&str>;

    /// Return the agent icon string, if present.
    fn agent_icon(&self) -> Option<&str>;

    /// Switch to the named agent, reading its persona file from disk.
    /// Returns a `SwitchAgentResult` carrying the new identity and optional model.
    fn switch_agent(
        &mut self,
        agent_name: &str,
        cwd: &std::path::Path,
        agents_dir: &std::path::Path,
        agents_config: &crate::config::AgentsConfig,
    ) -> Result<crate::conversation::state::persona::SwitchAgentResult, String>;
}

// endregion: --- PersonaManager

// region:    --- MultiAgentManager

/// Manages multi-agent coordination: agent registry.
pub trait MultiAgentManager {
    /// Return the available agent summaries for preamble injection.
    fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary];

    /// Return the agents configuration.
    fn agents_config(&self) -> &crate::config::AgentsConfig;
}

// endregion: --- MultiAgentManager

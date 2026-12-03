//! The runtime's accessor surface: what a composition root's consumers read
//! back from the composed value.

use std::sync::{Arc, Mutex};

use nu_protocol::LabeledError;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use super::PendingPermissions;
use crate::conversation::managers::SessionManager;
use crate::tools::closure::ClosureEvaluator;

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        >,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    // ── Phase I accessor methods ────────────────────────────────────

    /// Spawn a future on the tokio runtime.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.spawn(future)
    }

    /// Return a clone of the interactive-mode pending-decision map.
    ///
    /// The orchestrator's main thread calls this before spawning the worker so it
    /// can hold its own `Arc` clone and manipulate the map when the user delivers
    /// a permission decision through the TUI (see `PermissionStage`).
    ///
    /// Returns `None` in TTY mode.
    pub fn interactive_pending_arc(&self) -> Option<PendingPermissions> {
        self.interactive_pending.as_ref().map(Arc::clone)
    }

    pub fn provider_name(&self) -> &str {
        &self.provider.provider_config().provider
    }

    pub fn model(&self) -> &str {
        &self.provider.provider_config().model
    }

    pub fn max_context_tokens(&self) -> Option<u64> {
        self.provider
            .provider_config()
            .max_context_tokens
            .map(u64::from)
    }

    pub fn startup_plugin_config(&self) -> Option<&crate::config::PluginConfig> {
        self.provider.startup_plugin_config()
    }

    pub fn agent_identity(&self) -> Option<&str> {
        self.persona.agent_identity()
    }

    pub fn persona_body_len(&self) -> Option<usize> {
        self.persona.persona_body_len()
    }

    pub fn agent_description(&self) -> Option<&str> {
        self.persona.agent_description()
    }

    pub fn agent_icon(&self) -> Option<&str> {
        self.persona.agent_icon()
    }

    pub fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        self.mcp_state.mcp_caller_cwd()
    }

    pub fn mcp_lifecycle_projection(&self) -> &[crate::tools::mcp::runtime::McpServerLifecycle] {
        self.mcp_state.mcp_lifecycle_projection()
    }

    pub fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary] {
        self.multi_agent.available_agent_summaries()
    }

    // ── Model identity and switching ────────────────────────────────

    /// The active model configuration.
    pub fn provider_config(&self) -> &crate::config::Config {
        self.provider.provider_config()
    }

    /// The active model configuration, mutably.
    ///
    /// The primitive the model-switch paths are built from:
    /// [`Self::rename_model`] changes the name through it, and a surface that
    /// simulates a provider it cannot reach (the session selector's failure
    /// path) rewrites the block here.
    pub fn provider_config_mut(&mut self) -> &mut crate::config::Config {
        self.provider.provider_config_mut()
    }

    /// Drop the cached provider client, so the next build creates a new one.
    ///
    /// [`Self::rename_model`] leaves the cache alone on purpose: the erased
    /// model is rebuilt from the cached client, which no model name changes.
    pub fn invalidate_provider_cache(&mut self) {
        self.provider.invalidate_cache();
    }

    /// Rename the active model, returning the name it replaced.
    ///
    /// A surface that swaps the model without the core switch — ACP's session
    /// selector does — rebuilds from the cached client with
    /// [`Self::build_dyn_model`] and installs the result with
    /// [`Self::replace_dyn_model`]. A failed rebuild restores the previous name
    /// with a second call. The context-window gate and the session record are
    /// deliberately absent here: [`ModelSwitching::switch_model`](crate::protocol::model_switching::ModelSwitching::switch_model) is the gated
    /// switch.
    pub fn rename_model(&mut self, model: &str) -> String {
        std::mem::replace(
            &mut self.provider.provider_config_mut().model,
            model.to_string(),
        )
    }

    /// Build the erased completion model from the cached client.
    pub async fn build_dyn_model(
        &mut self,
    ) -> Result<rig::DynModel<rig::operation::Completion>, LabeledError> {
        self.provider.build_dyn_model().await
    }

    /// Install `model` as the runtime's shared model.
    ///
    /// Installing also clears the staleness a switch set: the caller built this
    /// model for the config in force, so it is what the next use must serve.
    pub fn replace_dyn_model(&self, model: rig::DynModel<rig::operation::Completion>) {
        self.dyn_model.install(model);
    }

    /// The engine handle the composition root installed.
    ///
    /// The part is carried for the surfaces that execute Nu closures against it;
    /// no path in this crate reads it back.
    pub fn engine(&self) -> Arc<dyn ClosureEvaluator> {
        Arc::clone(&self.engine)
    }

    /// The agent snapshot this session publishes its identity from.
    pub fn agent_context(&self) -> &crate::agent_context::AgentContext {
        &self.agent_context
    }

    // ── Session surface ──────────────────────────────────────────────

    /// A handle on the runtime's bus.
    ///
    /// The ACP session manager holds it to publish and subscribe on the
    /// session's channels without locking the runtime. Handing the whole bus
    /// out is the shape ARCH-8 counts; a session manager that took only the
    /// channels it uses would not need this accessor, so narrowing it belongs
    /// to the bus slice.
    pub fn bus_handle(&self) -> crate::bus::Bus {
        self.bus.clone()
    }

    /// The session's cumulative usage cells, shared with the runtime.
    ///
    /// A clone of the handle reads the same cells; unlike
    /// [`SessionPersistence::session_usage`](crate::session::management::SessionPersistence::session_usage) it needs no runtime lock.
    pub fn session_usage_handle(&self) -> crate::hook::TurnUsage {
        self.session_usage.clone()
    }

    /// The persona directory the agent selector reads.
    pub fn agents_dir(&self) -> &std::path::Path {
        &self.paths.agents_dir
    }

    /// The resolved application paths.
    pub fn paths(&self) -> &crate::config::Paths {
        &self.paths
    }

    /// The agents config the persona resolver reads.
    pub fn agents_config(&self) -> &crate::config::AgentsConfig {
        self.multi_agent.agents_config()
    }

    // ── Tools and permissions ────────────────────────────────────────

    /// The tool definitions the model can see: registered tools filtered by the
    /// MCP registry and the permission policy.
    pub fn visible_tool_definitions(&self) -> Vec<crate::types::ToolDefinition> {
        self.tools.active_definitions(
            self.mcp_state.mcp_registry(),
            self.permission_state.permissions(),
        )
    }

    /// The permission policy in force.
    pub fn permissions(&self) -> &crate::tools::authz::PermissionsConfig {
        self.permission_state.permissions()
    }

    /// The session's grant cache, shared with the policy in force.
    pub fn session_grants(&self) -> Arc<Mutex<crate::tools::authz::SessionGrantCache>> {
        self.permission_state.session_grants_arc()
    }

    /// Every tool definition registered with the runtime, before the MCP and
    /// permission filters.
    pub fn tool_definitions(&self) -> &[crate::types::ToolDefinition] {
        self.tools.tool_definitions()
    }

    /// Log the permission policy summary once for this session.
    ///
    /// [`CoreRuntime::execute_turn`](crate::protocol::contracts::CoreRuntime::execute_turn) calls it before the first turn; a surface
    /// that reports the policy before any turn runs calls it itself.
    pub fn emit_permission_summary(&mut self) {
        self.permission_state.emit_startup_summary_once();
    }

    // ── Compaction and persona ───────────────────────────────────────

    /// The hook-driven compaction machinery: the compactor, carrying rig's
    /// compaction settings and the spec it is fitted to.
    pub fn compaction(&self) -> &crate::conversation::compaction::compactor::NuCompactor {
        &self.compaction
    }

    /// The persona body the active agent resolved, when it has one.
    pub fn agent_persona_body(&self) -> Option<&str> {
        self.persona.agent_persona_body()
    }

    /// The cached `AGENTS.md` chain the preamble carries, when loaded.
    pub fn cached_agents_chain(&self) -> Option<&str> {
        self.persona.cached_agents_chain()
    }

    // ── End Phase I accessor methods ────────────────────────────────
}

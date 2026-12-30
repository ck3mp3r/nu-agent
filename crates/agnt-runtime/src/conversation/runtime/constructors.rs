//! The composed production runtime's constructor: the parts a composition root
//! hands in, and the derived state this module builds from them.

use std::sync::{Arc, Mutex};

use super::AgentConversationRuntime;
use crate::error::RuntimeError;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;

// region:    --- Constructors

use super::super::runtime_build::RuntimeBuildParams;
use super::super::runtime_parts::RuntimeParts;

impl AgentConversationRuntime {
    /// Compose the runtime from the parts a composition root supplies and the
    /// configuration only this constructor knows how to apply.
    ///
    /// `parts` carries what cannot be derived — provider, tools, session,
    /// persona, multi-agent state, engine, bus — one named field each, so a
    /// composition site that omits a part does not compile. Everything else is
    /// built here: the erased models, the MCP and permission state, the hook
    /// context and the compaction config.
    pub async fn compose(
        parts: RuntimeParts,
        config: RuntimeBuildParams,
    ) -> Result<Self, RuntimeError> {
        use super::super::state::mcp::McpState;
        use super::super::state::permission::PermissionState;
        use crate::config::defaults;
        use crate::conversation::compaction::compactor::NuCompactor;
        use rig::DynModel;
        use rig::operation::Completion;

        let RuntimeParts {
            provider,
            tools,
            session,
            persona,
            multi,
            engine,
            bus,
        } = parts;
        // The active model configuration. `RuntimeBuildParams` carries it in its
        // own `config` field; every model identity below is derived from it.
        let active_config = config.config;

        // The child-priority policy is a startup fact: the degraded warning is
        // recorded once, here, and each spawn decides from the same PATH value.
        crate::child_priority::ChildPriority::probe().warn_if_degraded();

        // Extract max_tool_result_bytes before the config is consumed below.
        let max_tool_result_bytes = active_config
            .max_tool_result_bytes
            .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES);
        // The agent snapshot reports the model the runtime starts on. Every switch
        // refreshes it from the post-switch state.
        let agent_context = config.agent_context;
        agent_context.set_model(crate::protocol::picker::format_model_identity(
            &active_config.provider,
            &active_config.model,
            active_config.reasoning.as_ref(),
        ));
        // Resolve the repetition-guard flag before the config is consumed below:
        // when unset, the guard defaults to enabled.
        let repetition_guard = active_config
            .repetition_guard
            .unwrap_or(defaults::REPETITION_GUARD_ENABLED);
        // The summarizer is the active model: every compaction call and the notes
        // call run on it. The planning spec is the active model's too: rig-memory
        // sizes each summarized portion to its context window.
        let compaction_config = &active_config;
        log::info!(
            "compaction model: {}/{} (the active model)",
            compaction_config.provider,
            compaction_config.model
        );
        // The compaction settings ARE rig's `[compaction]` table: a missing block
        // leaves rig's own defaults, and a key rig does not define was refused by
        // the loader, not silently dropped here.
        let compaction_settings = config
            .plugin_config
            .as_ref()
            .and_then(|plugin_config| plugin_config.compaction)
            .unwrap_or_default();

        // The shared model is the single point of model identity: the agent is
        // built from it on every turn. The slot starts pending, so the startup
        // path builds no model and creates no provider client: the first turn
        // builds both ([`AgentRuntime::ensure_active_model`]), and a switch
        // marks the slot stale for its next use to rebuild. Until that build
        // the cell holds no model and `try_built` answers `None`, so a
        // `/compact` before the first turn publishes its request and starts no
        // sweep.
        //
        // The planning spec follows the build: rig files a spec under the vendor
        // its wire reports, so the resolution takes that name. No wire exists
        // here, so the vendor is the config's own spelling
        // ([`Config::rig_vendor_fallback`]) — the spec this compactor starts
        // on. The first build re-resolves it from the wire, as a switch does.
        let compaction_spec = compaction_config.compaction_spec(
            config
                .plugin_config
                .as_ref()
                .and_then(|plugin_config| plugin_config.models_cache.as_ref()),
            provider.wire_vendor(),
        );
        let dyn_model = crate::conversation::state::provider::ModelSlot::pending();

        // The compactor summarizes with the active model: the runtime's own
        // shared model cell, so every model rebuild reaches it, unless a
        // composition root built the model itself. That cell is empty until the
        // slot's first build. It is a standalone service invoked directly by
        // the hook's compaction logic and by `/compact`.
        let compactor_model: Arc<Mutex<Option<DynModel<Completion>>>> = match config.compactor_model
        {
            Some(compactor_model) => compactor_model,
            None => dyn_model.cell(),
        };
        let compactor = NuCompactor::from_shared_model(
            compactor_model,
            bus.clone(),
            compaction_settings,
            compaction_spec,
        );

        // Surface what reading the session repaired, such as an image whose blob is
        // gone. A session that cannot be read still opens; the next save reports it.
        if let Some(session_id) = config.final_session_id.as_deref() {
            session.warn_repairs(session_id).await;
        }

        let compaction = compactor;

        // The session's plugins: the composition root loads them through this host
        // ([`PluginHost::load`]), which installs each declared handler and spawns
        // the session observer as its last step. Delivery is the observer's; load
        // dispatches no notification. A runtime composed with a host that loaded
        // nothing runs no plugin, and fires no notification on an empty list. The
        // host carries the resolved config, so a plugin's `agent-config` reads what
        // the user configured rather than an empty default.
        let plugin_host = crate::plugin::PluginHost::new(
            config.cwd.clone(),
            config.tool_server_handle.clone(),
            bus.clone(),
            config.plugin_config.clone().unwrap_or_default(),
        )
        .with_agents_dir(config.paths.agents_dir.clone());

        Ok(Self {
            runtime: config.runtime,
            tool_server_handle: config.tool_server_handle,
            tool_budget: config.tool_budget,
            provider,
            tools,
            mcp_state: McpState::new(
                config.mcp_runtime,
                config.mcp_lifecycle_projection,
                config.mcp_server_configs,
                config.mcp_caller_cwd,
                config.mcp_registry,
                max_tool_result_bytes,
                config.vault,
            ),
            engine,
            plugin_host,
            plugin_load: None,
            plugin_declared: Vec::new(),
            final_session_id: config.final_session_id,
            permission_state: PermissionState::new(
                config.base_permissions,
                config.effective_permissions,
                config.cli_permissions_overlay,
                crate::tools::authz::SessionGrantCache::default(),
                config.permissions_startup_summary,
            ),
            session,
            persona,
            multi_agent: multi,
            cwd: config.cwd,
            paths: config.paths,
            interactive_pending: None,
            gate_channels: None,
            _gate_teardown: None,
            circuit_breaker: Arc::new(Mutex::new(McpCircuitBreaker::default())),
            doom_state: Arc::new(Mutex::new(crate::hook::DoomLoopState::default())),
            output_repetition: Arc::new(Mutex::new(
                crate::hook::output_repetition::RepetitionState::default(),
            )),
            repetition_guard,
            meter: crate::hook::AnchorMeter::default(),
            bus,
            agent_context,
            session_usage: crate::hook::TurnUsage::default(),
            store_latch: Default::default(),
            dyn_model,
            compaction,
        })
    }
}

// endregion: --- Constructors

//! The plugin journey harness: a real `AgentConversationRuntime` over a real
//! plugin host, driven by a scripted model.
//!
//! Assembly mirrors the runtime's own test harness: the runtime is
//! hand-constructed, the model is a `MockCompletionModel`, and the plugin host
//! evaluates nushell in-process on its own embedded engine. No HTTP, TLS,
//! keychain, database, or `nu` subprocess of the agent's own is touched.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rig::completion::CompletionRequest;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use tokio::task::JoinHandle;

use super::Result;
use super::fixtures;

use crate::agent_context::AgentContext;
use crate::bus::{AgentEvent, AgentTx, Bus};
use crate::config::Config;
use crate::config::cmd_refs::ProcessCmdRunner;
use crate::config::plugin_load::resolve_cmd_timeout;
use crate::conversation::compaction::compactor::NuCompactor;
use crate::conversation::providers::CachedProviderClient;
use crate::conversation::runtime::{AgentConversationRuntime, AgentRuntime};
use crate::conversation::state::mcp::McpState;
use crate::conversation::state::memory::MemoryState;
use crate::conversation::state::multi_agent::MultiAgentState;
use crate::conversation::state::permission::PermissionState;
use crate::conversation::state::persona::PersonaState;
use crate::conversation::state::provider::{ModelSlot, ProviderState};
use crate::conversation::state::tool::ToolState;
use crate::hook::agent_hook::DoomLoopState;
use crate::hook::output_repetition::RepetitionState;
use crate::plugin::PluginHost;
use crate::tools::authz::{PermissionsConfig, SessionGrantCache, ToolVisibility};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;
use crate::types::{Message, ToolDefinition, ToolServer, ToolServerHandle, UserContent};

// region:    --- Types

/// A runtime, its scripted model, and the tempdir behind them.
///
/// The runtime owns the plugin host, so every seam assertion reads the runtime
/// the journey drove rather than a harness copy of it.
pub(super) struct PluginHarness {
    pub(super) runtime: AgentConversationRuntime,
    pub(super) model: MockCompletionModel,
    pub(super) bus: Bus,
    /// The tempdir this harness owns, `None` when the caller owns the root.
    ///
    /// Two harnesses over one root render one cwd, so the bytes of their
    /// requests differ only by what the test varies.
    pub(super) temp_dir: Option<tempfile::TempDir>,
    /// The directory the runtime runs in: the cwd its system block renders.
    root: PathBuf,
    /// The process-wide agent channel this harness drives, and the observer task
    /// subscribed to it.
    ///
    /// A real surface creates the channel at mode entry and owns it; the harness
    /// stands in for that surface, so it publishes the same `Started`/`Shutdown`
    /// pair and drains the same observer.
    agent_tx: Option<AgentTx>,
    agent_observer: Option<JoinHandle<()>>,
}

// endregion: --- Types

// region:    --- PluginHarness

impl PluginHarness {
    /// Load `scenario`'s fixture config and assemble a runtime over its plugins.
    pub(super) async fn build(scenario: &str, model: MockCompletionModel) -> Result<Self> {
        let temp_dir = tempfile::tempdir()?;
        let root = temp_dir.path().to_path_buf();
        Self::assemble_harness(&root, Some(temp_dir), scenario, model, true).await
    }

    /// Load `scenario`'s fixture config and assemble a runtime over its plugins,
    /// in the caller's `root`.
    pub(super) async fn build_at(
        root: &Path,
        scenario: &str,
        model: MockCompletionModel,
    ) -> Result<Self> {
        Self::assemble_harness(root, None, scenario, model, true).await
    }

    /// Assemble a runtime in the caller's `root` with no plugin loaded.
    ///
    /// The control a request-shape comparison needs: the same cwd, persona and
    /// config as [`Self::build`] over the same directory, so the two requests
    /// differ only by what the plugins contributed.
    pub(super) async fn build_without_plugins_at(
        root: &Path,
        scenario: &str,
        model: MockCompletionModel,
    ) -> Result<Self> {
        Self::assemble_harness(root, None, scenario, model, false).await
    }

    /// Assemble a harness at `root`, loading the scenario's plugins when
    /// `load_plugins` is set.
    async fn assemble_harness(
        root: &Path,
        temp_dir: Option<tempfile::TempDir>,
        scenario: &str,
        model: MockCompletionModel,
        load_plugins: bool,
    ) -> Result<Self> {
        let config_path = fixtures::config(scenario);
        let timeout = resolve_cmd_timeout(&config_path, &crate::utils::env_map::process_env())?;
        let plugin_config =
            crate::config::PluginConfig::load_from(&config_path, &ProcessCmdRunner::new(timeout))?;

        let bus = Bus::default();
        let tool_server_handle = ToolServer::new().run();
        let mut host = PluginHost::new(
            root.to_path_buf(),
            tool_server_handle.clone(),
            bus.clone(),
            plugin_config.clone(),
        );

        if load_plugins {
            let plugins_dir = fixtures::plugin_dir(&config_path)?;
            host.load(&plugins_dir, AgentContext::default()).await;
        }

        // The tools register into the server while the host loads, so the
        // definitions are snapshotted after it: that order is the loader's contract.
        let permissions = PermissionsConfig::from_plugin_config(
            &plugin_config,
            true,
            ToolVisibility::DenyExcluded,
        );
        let provider =
            ProviderState::with_client(runtime_config(), CachedProviderClient::Mock(model.clone()));
        let runtime = assemble(
            provider,
            model.clone(),
            root,
            tool_server_handle,
            bus.clone(),
            host,
            permissions,
        )?;
        // A real surface owns the process-wide agent channel. The harness stands
        // in for it, so the session's plugins subscribe before the start is
        // published and hear it.
        let agent_tx = AgentTx::new("agent", 16);
        let agent_observer = runtime.observe_agent_events(&agent_tx);
        let _ = agent_tx
            .send(AgentEvent::Started {
                mode: "test".to_string(),
            })
            .await;

        Ok(Self {
            runtime,
            model,
            bus,
            temp_dir,
            root: root.to_path_buf(),
            agent_tx: Some(agent_tx),
            agent_observer,
        })
    }

    /// Root of the harness tempdir: the runtime cwd and the store root.
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// End the session: the surface's last call, after its last turn.
    ///
    /// Publishes the process-wide `Shutdown` and drains the observer that carries
    /// it, so every `on_agent_stopped` handler has run when this returns. Then
    /// gives the session-class observer its bounded moment.
    pub(super) async fn shutdown(&mut self) -> Result<()> {
        if let Some(agent_tx) = self.agent_tx.take() {
            let _ = agent_tx
                .send(AgentEvent::Shutdown {
                    reason: "completed".to_string(),
                })
                .await;
            drop(agent_tx);
        }
        if let Some(observer) = self.agent_observer.take() {
            let _ = tokio::time::timeout(crate::plugin::PLUGIN_DRAIN_TIMEOUT, observer).await;
        }
        self.runtime.plugin_host.shutdown().await;
        Ok(())
    }

    /// The names of the tools the rig tool server holds.
    pub(super) fn tool_names(&self) -> Vec<String> {
        self.runtime
            .tool_server_handle
            .snapshot()
            .definitions()
            .iter()
            .map(|definition| definition.name.as_str().to_string())
            .collect()
    }

    /// Every request the scripted model received, in order.
    pub(super) fn requests(&self) -> Vec<CompletionRequest> {
        self.model.requests()
    }

    /// The conversation the runtime persisted for its session.
    pub(super) async fn conversation(&self) -> Result<Vec<Message>> {
        let session_id = self
            .runtime
            .final_session_id
            .as_deref()
            .ok_or("the harness runtime must carry a session id")?;
        let store = self
            .runtime
            .session
            .inner_memory()
            .rig_store(session_id)
            .await
            .map_err(|e| format!("rig store should open: {e:?}"))?;
        let conversation = rig_memory::load(&*store, session_id)
            .map_err(|e| format!("rig store should load: {e:?}"))?;
        Ok(conversation
            .messages()
            .iter()
            .map(|message| (**message).clone())
            .collect())
    }
}

// endregion: --- PluginHarness

// region:    --- Support

/// A runtime config that never reaches a real provider: the mock client is
/// injected, and retries are disabled so a failing turn fails fast.
fn runtime_config() -> Config {
    Config {
        provider: "mock".to_string(),
        model: "mock-model".to_string(),
        max_retries: Some(0),
        retry_base_delay_ms: Some(1),
        ..Config::default()
    }
}

/// A deterministic streaming model used by the compactor, so compaction never
/// invokes a real LLM.
fn summary_model() -> MockCompletionModel {
    let turns: Vec<Vec<MockStreamEvent>> = (0..4)
        .map(|_| {
            vec![
                MockStreamEvent::Text("summary".to_string()),
                MockStreamEvent::final_response_with_default_usage(),
            ]
        })
        .collect();
    MockCompletionModel::from_stream_turns(turns)
}

/// Assemble a runtime over the loaded plugin host, in `root`.
fn assemble(
    provider: ProviderState,
    model: MockCompletionModel,
    root: &Path,
    tool_server_handle: ToolServerHandle,
    bus: Bus,
    host: PluginHost,
    permissions: PermissionsConfig,
) -> Result<AgentConversationRuntime> {
    let cwd = root.to_path_buf();
    let engine = host.evaluator();
    // The catalog the turn dispatches on: every tool the server holds, the plugin
    // tools included, read once the load has installed them.
    let tool_definitions = tool_server_handle
        .snapshot()
        .definitions()
        .iter()
        .map(|definition| (**definition).clone())
        .collect::<Vec<ToolDefinition>>();
    let compaction = NuCompactor::from_shared_model(
        Arc::new(Mutex::new(Some(summary_model().erase()))),
        bus.clone(),
        rig_memory::CompactionSettings {
            keep_recent_tokens: 1,
            ..rig_memory::CompactionSettings::default()
        },
        crate::conversation::compaction::compactor::resolve_model_spec(
            "openai",
            "gpt-4o",
            Some(200_000),
            Some(1_024),
            None,
        ),
    );

    Ok(AgentRuntime {
        _gate_teardown: None,
        runtime: tokio::runtime::Handle::current(),
        tool_server_handle,
        tool_budget: crate::tools::handler::builtin_tool::ToolBudget::from_config(
            &crate::config::Config::default(),
        ),
        store_latch: Default::default(),
        mcp_state: McpState::new(
            None,
            Vec::new(),
            Vec::new(),
            Some(cwd.clone()),
            McpToolRegistry::empty(),
            4096,
            None,
        ),
        permission_state: PermissionState::new(
            permissions.clone(),
            permissions,
            None,
            SessionGrantCache::default(),
            "plugin journey permissions".to_string(),
        ),
        engine,
        final_session_id: Some("test-session".to_string()),
        cwd,
        paths: crate::test_support::paths_in(root),
        interactive_pending: None,
        gate_channels: None,
        circuit_breaker: Arc::new(Mutex::new(McpCircuitBreaker::default())),
        doom_state: Arc::new(Mutex::new(DoomLoopState::default())),
        output_repetition: Arc::new(Mutex::new(RepetitionState::default())),
        repetition_guard: true,
        meter: crate::hook::AnchorMeter::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus,
        provider,
        tools: ToolState::new(
            tool_definitions.clone(),
            tool_definitions,
            ClosureRegistry::default(),
        ),
        session: MemoryState::new(crate::session::RigStoreConfig::in_memory()),
        persona: PersonaState::new(
            Some("plugin journey persona".to_string()),
            Some("test-agent".to_string()),
            Some("test description".to_string()),
            None,
            None,
            None,
        ),
        multi_agent: MultiAgentState::new(Vec::new(), crate::config::AgentsConfig::default()),
        dyn_model: ModelSlot::from_model(model.erase()),
        compaction,
        agent_context: crate::agent_context::AgentContext::default(),
        plugin_host: host,
        plugin_load: None,
        plugin_declared: Vec::new(),
    })
}

/// A single-turn mock that streams `text` and finishes with default usage.
pub(super) fn text_model(text: &str) -> MockCompletionModel {
    MockCompletionModel::from_stream_turns([vec![
        MockStreamEvent::Text(text.to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]])
}

/// The text of the system message a request carries, when it carries one.
pub(super) fn system_text(request: &CompletionRequest) -> Option<String> {
    request
        .chat_history
        .iter()
        .find_map(|message| match &**message {
            Message::System { content } => Some(content.clone()),
            _ => None,
        })
}

/// The text parts of the message a request sends as its prompt, in order.
///
/// rig writes the prompt as the last message of the chat history; a turn-scoped
/// augmentation is its own leading part there, ahead of the prompt part.
pub(super) fn prompt_parts(request: &CompletionRequest) -> Vec<String> {
    let Some(prompt) = request.chat_history.last() else {
        return Vec::new();
    };
    let Message::User { content } = &**prompt else {
        return Vec::new();
    };
    content
        .iter()
        .filter_map(|item| match item {
            UserContent::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect()
}

// endregion: --- Support

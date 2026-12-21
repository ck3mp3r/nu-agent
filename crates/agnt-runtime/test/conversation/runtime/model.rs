//! The turn path against a model slot no build has filled.
//!
//! The runtime composes with the shared slot pending, so the first turn is the
//! consumer that pays the build. These tests pin that the build goes through the
//! turn path once, that the turn completes on it, and that a switch before any
//! build leaves the build to the next turn.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use nu_protocol::{LabeledError, Span};
use rig::DynModel;
use rig::operation::Completion;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use crate::config::{AgentsConfig, Config, PluginConfig};
use crate::conversation::compaction::compactor::{NuCompactor, resolve_model_spec};
use crate::conversation::managers::ProviderManager;
use crate::conversation::providers::CachedProviderClient;
use crate::conversation::runtime::AgentRuntime;
use crate::conversation::state::mcp::McpState;
use crate::conversation::state::memory::MemoryState;
use crate::conversation::state::multi_agent::MultiAgentState;
use crate::conversation::state::permission::PermissionState;
use crate::conversation::state::persona::PersonaState;
use crate::conversation::state::provider::{ModelSlot, ProviderState};
use crate::conversation::state::tool::ToolState;
use crate::conversation::turn::TurnEnd;
use crate::hook::agent_hook::DoomLoopState;
use crate::hook::output_repetition::RepetitionState;
use crate::protocol::contracts::CoreRuntime;
use crate::protocol::model_switching::ModelSwitching;
use crate::tools::authz::{PermissionsConfig, SessionGrantCache};
use crate::tools::closure::{ClosureRegistry, NoopEvaluator};
use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;
use crate::utils::value_ext::extract_response_text_from_value;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixture

/// The provider whose build is scripted, named for the model the config names,
/// and counted: the DI seam for the model build.
///
/// It answers no transport: `ensure_client_cached` is a no-op and the built
/// model is a scripted mock, so these tests construct no HTTP client.
pub(crate) struct BuildCountingProvider {
    inner: ProviderState,
    builds: Arc<AtomicUsize>,
    reply: String,
}

impl BuildCountingProvider {
    fn new(reply: &str) -> Self {
        Self {
            inner: ProviderState::new(
                Config {
                    provider: "ollama".to_string(),
                    model: "llama3".to_string(),
                    max_retries: Some(0),
                    retry_base_delay_ms: Some(1),
                    ..Config::default()
                },
                Some(PluginConfig::default()),
            ),
            builds: Arc::new(AtomicUsize::new(0)),
            reply: reply.to_string(),
        }
    }
}

impl ProviderManager for BuildCountingProvider {
    fn provider_config(&self) -> &Config {
        self.inner.provider_config()
    }

    fn provider_config_mut(&mut self) -> &mut Config {
        self.inner.provider_config_mut()
    }

    async fn ensure_client_cached(&mut self) -> core::result::Result<(), LabeledError> {
        Ok(())
    }

    fn cached_client(&self) -> Option<&CachedProviderClient> {
        self.inner.cached_client()
    }

    fn invalidate_cache(&mut self) {
        self.inner.invalidate_cache();
    }

    fn switch_model(&mut self, model_spec: &str) -> core::result::Result<String, String> {
        self.inner.switch_model(model_spec)
    }

    async fn build_dyn_model(
        &mut self,
    ) -> core::result::Result<DynModel<Completion>, LabeledError> {
        self.builds.fetch_add(1, Ordering::SeqCst);
        let model = self.inner.provider_config().model.clone();
        let spec = resolve_model_spec("ollama", &model, Some(8_000), None, None)
            .ok_or_else(|| LabeledError::new("the ollama vendor must resolve a planning spec"))?;
        Ok(scripted_model(&self.reply).priced_as(spec).erase())
    }

    fn wire_vendor(&self) -> Option<&str> {
        self.inner.wire_vendor()
    }

    fn startup_plugin_config(&self) -> Option<&PluginConfig> {
        self.inner.startup_plugin_config()
    }
}

/// A mock model scripted to answer `reply` on a stream, four times over: a turn
/// consumes one reply and a compaction sweep may consume more.
fn scripted_model(reply: &str) -> MockCompletionModel {
    MockCompletionModel::from_stream_turns((0..4).map(|_| {
        vec![
            MockStreamEvent::Text(reply.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ]
    }))
}

/// A runtime the way a composition root leaves it: the shared model slot
/// pending, the compactor sharing that slot's cell, and a provider whose build
/// is scripted and counted.
pub(crate) struct PendingFixture {
    pub(crate) runtime:
        AgentRuntime<BuildCountingProvider, ToolState, MemoryState, PersonaState, MultiAgentState>,
    pub(crate) builds: Arc<AtomicUsize>,
    pub(crate) session_id: String,
    _temp_dir: tempfile::TempDir,
}

/// Assemble a runtime over a pending slot.
///
/// The parts mirror the production composition root's: the slot starts pending,
/// the compactor shares its cell, and the store is in memory.
pub(crate) fn pending_fixture(reply: &str) -> Result<PendingFixture> {
    let temp_dir = tempfile::tempdir()?;
    let cwd = temp_dir.path().to_path_buf();
    let bus = crate::bus::Bus::default();
    let provider = BuildCountingProvider::new(reply);
    let builds = Arc::clone(&provider.builds);
    let dyn_model = ModelSlot::pending();
    let compaction = NuCompactor::from_shared_model(
        dyn_model.cell(),
        bus.clone(),
        rig_memory::CompactionSettings {
            keep_recent_tokens: 1,
            ..rig_memory::CompactionSettings::default()
        },
        resolve_model_spec("openai", "gpt-4o", Some(200_000), Some(1_024), None),
    );
    let tool_server_handle = rig::tool::server::ToolServer::new().run();
    let session_id = "test-session".to_string();
    let runtime = AgentRuntime {
        runtime: tokio::runtime::Handle::current(),
        plugin_host: crate::plugin::PluginHost::new(
            cwd.clone(),
            tool_server_handle.clone(),
            bus.clone(),
            PluginConfig::default(),
        ),
        plugin_load: None,
        plugin_declared: Vec::new(),
        tool_server_handle,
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
            PermissionsConfig::safe_defaults(true),
            PermissionsConfig::safe_defaults(true),
            None,
            SessionGrantCache::default(),
            "test permissions summary".to_string(),
        ),
        engine: Arc::new(NoopEvaluator),
        final_session_id: Some(session_id.clone()),
        cwd,
        paths: crate::test_support::paths_in(temp_dir.path()),
        interactive_pending: None,
        gate_channels: None,
        _gate_teardown: None,
        circuit_breaker: Arc::new(std::sync::Mutex::new(McpCircuitBreaker::default())),
        doom_state: Arc::new(std::sync::Mutex::new(DoomLoopState::default())),
        output_repetition: Arc::new(std::sync::Mutex::new(RepetitionState::default())),
        repetition_guard: true,
        meter: crate::hook::AnchorMeter::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus,
        provider,
        tools: ToolState::new(Vec::new(), Vec::new(), ClosureRegistry::default()),
        session: MemoryState::new(crate::session::RigStoreConfig::in_memory()),
        persona: PersonaState::new(
            Some("persona body".to_string()),
            Some("test-agent".to_string()),
            Some("test description".to_string()),
            Some("robot".to_string()),
            Some("agents chain".to_string()),
            Some("available skills".to_string()),
        ),
        multi_agent: MultiAgentState::new(Vec::new(), AgentsConfig::default()),
        dyn_model,
        compaction,
        agent_context: crate::agent_context::AgentContext::default(),
    };
    Ok(PendingFixture {
        runtime,
        builds,
        session_id,
        _temp_dir: temp_dir,
    })
}

/// The response text a completed turn reports.
fn completed_text(end: TurnEnd) -> Result<String> {
    let value = match end {
        TurnEnd::Completed { value } => value,
        TurnEnd::Failed(failure) => {
            return Err(format!("the turn should complete: {}", failure.error).into());
        }
        other => return Err(format!("the turn should complete; got {other:?}").into()),
    };
    Ok(extract_response_text_from_value(&value))
}

// endregion: --- Fixture

// region:    --- Tests

/// WHEN the first turn runs against a never-built slot, THEN the turn path
/// SHALL build the model exactly once and the turn SHALL complete on it.
#[tokio::test]
async fn first_turn_builds_the_model_once_and_completes() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = pending_fixture("answer from the built model")?;
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        0,
        "composing a pending slot asks for no build"
    );
    assert!(
        fixture.runtime.compaction().model().is_none(),
        "the shared cell holds no model before the first turn"
    );

    // -- Exec
    let reply = completed_text(
        fixture
            .runtime
            .execute_turn("hi".to_string(), None, Span::test_data(), None)
            .await,
    )?;

    // -- Check
    assert_eq!(reply, "answer from the built model");
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        1,
        "the first turn pays the build, and only once"
    );
    assert_eq!(
        fixture
            .runtime
            .compaction()
            .model()
            .and_then(|model| model.id().map(str::to_string)),
        Some("llama3".to_string()),
        "the build reaches the compactor's wire"
    );
    Ok(())
}

/// WHEN a second turn runs after the first, THEN THE turn path SHALL serve the
/// model the first turn built and build nothing again.
#[tokio::test]
async fn a_later_turn_serves_the_built_model() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = pending_fixture("answer from the built model")?;
    completed_text(
        fixture
            .runtime
            .execute_turn("hi".to_string(), None, Span::test_data(), None)
            .await,
    )?;

    // -- Exec
    let reply = completed_text(
        fixture
            .runtime
            .execute_turn("again".to_string(), None, Span::test_data(), None)
            .await,
    )?;

    // -- Check
    assert_eq!(reply, "answer from the built model");
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        1,
        "only the first turn builds"
    );
    Ok(())
}

/// IF a switch happens before any build, THEN the slot SHALL stay un-built and
/// the next turn SHALL build the switched-to model.
#[tokio::test]
async fn a_switch_before_any_build_leaves_the_build_to_the_next_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = pending_fixture("answer from the switched-to model")?;

    // -- Exec: the switch itself pays no build.
    fixture
        .runtime
        .switch_model("ollama/small")
        .await
        .map_err(|e| format!("the model switch should succeed: {e}"))?;

    // -- Check: still un-built, and no build was asked for.
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        0,
        "a switch waits on no transport"
    );
    assert!(
        fixture.runtime.compaction().model().is_none(),
        "the slot stays empty until the next use"
    );

    // -- Exec: the next turn pays the build.
    let reply = completed_text(
        fixture
            .runtime
            .execute_turn("hi".to_string(), None, Span::test_data(), None)
            .await,
    )?;

    // -- Check
    assert_eq!(reply, "answer from the switched-to model");
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        1,
        "the turn builds the model the switch left pending"
    );
    assert_eq!(
        fixture
            .runtime
            .compaction()
            .model()
            .and_then(|model| model.id().map(str::to_string)),
        Some("small".to_string()),
        "the build lands on the switched-to model"
    );
    Ok(())
}

// endregion: --- Tests

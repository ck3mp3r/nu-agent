//! Shared harness for runtime tests that drive the real
//! `AgentConversationRuntime` through its trait methods.
//!
//! The runtime is hand-constructed (every field is `pub`) with a
//! `MockCompletionModel` injected through `ProviderState::with_client`, so no
//! HTTP transport, TLS provider, keychain, or database is touched.

use std::sync::{Arc, Mutex};

use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::*;
use crate::config::{AgentsConfig, Config};
use crate::conversation::compaction::compactor::NuCompactor;
use crate::conversation::managers::ProviderManager;
use crate::conversation::providers::CachedProviderClient;
use crate::conversation::state::mcp::McpState;
use crate::conversation::state::memory::MemoryState;
use crate::conversation::state::multi_agent::MultiAgentState;
use crate::conversation::state::permission::PermissionState;
use crate::conversation::state::persona::PersonaState;
use crate::conversation::state::provider::ProviderState;
use crate::conversation::state::tool::ToolState;
use crate::hook::agent_hook::DoomLoopState;
use crate::hook::output_repetition::RepetitionState;
use crate::tools::authz::{PermissionsConfig, SessionGrantCache};
use crate::tools::closure::{ClosureRegistry, NoopEvaluator};
use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;

use crate::conversation::turn::TurnEnd;

/// The response value a completed turn end reports.
///
/// A scenario that expects a completed turn fails with the failure's own
/// user-facing message instead of a type error, so the reason is never lost.
pub(super) fn expect_completed(end: TurnEnd) -> Result<serde_json::Value> {
    match end {
        TurnEnd::Completed { value } => Ok(value),
        TurnEnd::Failed(failure) => {
            Err(format!("the turn should complete: {}", failure.error).into())
        }
        other => Err(format!("the turn should complete; got {other:?}").into()),
    }
}

/// A constructed runtime plus the tempdir backing its session store.
pub(super) struct RuntimeFixture {
    pub(super) runtime: AgentConversationRuntime,
    pub(super) temp_dir: tempfile::TempDir,
}

impl RuntimeFixture {
    /// Root of the fixture's tempdir — the runtime cwd and the store root.
    pub(super) fn root(&self) -> &std::path::Path {
        self.temp_dir.path()
    }

    /// Write a persona file into `<cwd>/.agents/<name>.md` so `switch_agent`
    /// resolves it from the cwd directory.
    pub(super) fn write_persona(&self, name: &str, contents: &str) -> Result<()> {
        write_persona_at(self.root(), name, contents)
    }
}

/// Write a persona file into `<root>/.agents/<name>.md`.
///
/// A test that drives the runtime without a [`RuntimeFixture`] writes its
/// personas through this one implementation.
pub(super) fn write_persona_at(root: &std::path::Path, name: &str, contents: &str) -> Result<()> {
    let dir = root.join(".agents");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{name}.md")), contents)?;
    Ok(())
}

/// A runtime config that never reaches a real provider: the mock client is
/// injected, and retries are disabled so a failing turn fails fast.
pub(super) fn runtime_config() -> Config {
    Config {
        provider: "mock".to_string(),
        model: "mock-model".to_string(),
        max_retries: Some(0),
        retry_base_delay_ms: Some(1),
        ..Config::default()
    }
}

/// A deterministic streaming model used by the compactor so compaction never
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

/// Build a runtime whose shared model and cached provider client are both the
/// given mock, with the MCP caller cwd set to the fixture root.
pub(super) fn make_runtime(model: MockCompletionModel) -> Result<RuntimeFixture> {
    build_fixture(model, true, McpToolRegistry::empty(), Vec::new())
}

/// Build a runtime with no MCP caller cwd, so `switch_agent` reports the
/// working directory as unavailable.
pub(super) fn make_runtime_without_caller_cwd(
    model: MockCompletionModel,
) -> Result<RuntimeFixture> {
    build_fixture(model, false, McpToolRegistry::empty(), Vec::new())
}

/// Build a runtime with a populated MCP registry and matching tool
/// definitions, so the MCP visibility counts are non-trivial.
pub(super) fn make_runtime_with_mcp(
    model: MockCompletionModel,
    registry: McpToolRegistry,
    tool_definitions: Vec<ToolDefinition>,
) -> Result<RuntimeFixture> {
    build_fixture(model, true, registry, tool_definitions)
}

fn build_fixture(
    model: MockCompletionModel,
    with_caller_cwd: bool,
    registry: McpToolRegistry,
    tool_definitions: Vec<ToolDefinition>,
) -> Result<RuntimeFixture> {
    let temp_dir = tempfile::tempdir()?;
    let provider =
        ProviderState::with_client(runtime_config(), CachedProviderClient::Mock(model.clone()));
    let runtime = assemble(
        provider,
        model,
        &temp_dir,
        with_caller_cwd,
        registry,
        tool_definitions,
    )?;
    Ok(RuntimeFixture { runtime, temp_dir })
}

/// Assemble a runtime over `provider`, every other part a test's.
///
/// Generic over the provider manager so a test can drive the switch paths via a
/// provider of its own — a build future that never resolves is the latency
/// contract's only witness, and no real provider can offer one. `temp_dir`
/// supplies the cwd and the store root and must outlive the runtime.
pub(super) fn assemble<Prov>(
    provider: Prov,
    model: MockCompletionModel,
    temp_dir: &tempfile::TempDir,
    with_caller_cwd: bool,
    registry: McpToolRegistry,
    tool_definitions: Vec<ToolDefinition>,
) -> Result<AgentRuntime<Prov, ToolState, MemoryState, PersonaState, MultiAgentState>>
where
    Prov: ProviderManager,
{
    let cwd = temp_dir.path().to_path_buf();
    let bus = crate::bus::Bus::default();
    // Keeps only the newest message, so a short conversation is still
    // summarized; the turn that message belongs to splits, which the scripted
    // summary model answers with its second turn.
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

    let tool_server_handle = rig::tool::server::ToolServer::new().run();

    Ok(AgentRuntime {
        runtime: tokio::runtime::Handle::current(),
        plugin_host: crate::plugin::PluginHost::new(
            cwd.clone(),
            tool_server_handle.clone(),
            bus.clone(),
            crate::config::PluginConfig::default(),
        ),
        plugin_load: None,
        plugin_declared: Vec::new(),
        tool_server_handle,
        tool_budget: crate::tools::handler::builtin_tool::ToolBudget::from_config(
            &crate::config::Config::default(),
        ),
        store_latch: Default::default(),
        mcp_state: McpState::new(
            None,
            Vec::new(),
            Vec::new(),
            with_caller_cwd.then(|| cwd.clone()),
            registry,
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
        final_session_id: Some("test-session".to_string()),
        cwd,
        paths: crate::test_support::paths_in(temp_dir.path()),
        interactive_pending: None,
        gate_channels: None,
        _gate_teardown: None,
        circuit_breaker: Arc::new(Mutex::new(McpCircuitBreaker::default())),
        doom_state: Arc::new(Mutex::new(DoomLoopState::default())),
        output_repetition: Arc::new(Mutex::new(RepetitionState::default())),
        repetition_guard: true,
        meter: crate::hook::AnchorMeter::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus: bus.clone(),
        provider,
        tools: ToolState::new(
            tool_definitions.clone(),
            tool_definitions,
            ClosureRegistry::default(),
        ),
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
        dyn_model: crate::conversation::state::provider::ModelSlot::from_model(model.erase()),
        compaction,
        agent_context: crate::agent_context::AgentContext::default(),
    })
}

/// `assemble` with a caller cwd and no MCP state: the switch paths' fixture.
pub(super) fn assemble_for_switch<Prov>(
    provider: Prov,
    model: MockCompletionModel,
    temp_dir: &tempfile::TempDir,
) -> Result<AgentRuntime<Prov, ToolState, MemoryState, PersonaState, MultiAgentState>>
where
    Prov: ProviderManager,
{
    assemble(
        provider,
        model,
        temp_dir,
        true,
        McpToolRegistry::empty(),
        Vec::new(),
    )
}

/// A single-turn mock that streams `text` and finishes with default usage.
pub(super) fn text_model(text: &str) -> MockCompletionModel {
    MockCompletionModel::from_stream_turns([vec![
        MockStreamEvent::Text(text.to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]])
}

/// Seed the fixture's conversation with `messages`: the store a compaction reads.
///
/// The availability gate asks the sweep's own planner, and a session with no
/// conversation has nothing to cut — a test that drives a real sweep must seed
/// the content the sweep would summarize.
pub(super) async fn seed_conversation(
    fixture: &RuntimeFixture,
    id: &str,
    messages: &[crate::types::Message],
) -> Result<()> {
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(id)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, id)?;
    conversation.extend(messages.iter().cloned());
    rig_memory::save(&*store, id, &mut conversation)?;
    Ok(())
}

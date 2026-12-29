use std::sync::Arc;

use rig::test_utils::MockCompletionModel;

use super::super::*;
use crate::config::Config;
use crate::conversation::compaction::compactor::NuCompactor;
use crate::conversation::state::memory::MemoryOf;
use crate::hook::agent_hook::DoomLoopState;
use crate::hook::output_repetition::RepetitionState;
use crate::hook::permission_resolver::{AsyncPermissionResolver, PermissionDecision};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;

pub(crate) fn default_circuit_breaker() -> Arc<std::sync::Mutex<McpCircuitBreaker>> {
    Arc::new(std::sync::Mutex::new(McpCircuitBreaker::default()))
}

pub(crate) fn default_doom_state() -> Arc<std::sync::Mutex<DoomLoopState>> {
    Arc::new(std::sync::Mutex::new(DoomLoopState::default()))
}

pub(crate) fn default_output_repetition() -> Arc<std::sync::Mutex<RepetitionState>> {
    Arc::new(std::sync::Mutex::new(RepetitionState::default()))
}

/// Repetition guard enabled by default so existing tests exercise detection.
pub(crate) fn default_repetition_guard() -> bool {
    true
}

/// A compaction meter that has reported nothing yet (no usage, no request).
pub(crate) fn default_meter() -> crate::hook::AnchorMeter {
    crate::hook::AnchorMeter::default()
}

/// Build a `MemoryOf` over an in-memory rig store (no compaction —
/// `CachedMemory` is used directly).
pub(super) fn make_compacting_memory() -> (tempfile::TempDir, MemoryOf) {
    let Ok(temp_dir) = tempfile::tempdir() else {
        panic!("a compacting memory fixture must own a temp dir");
    };
    let memory = Arc::new(crate::session::CachedMemory::new(
        crate::session::RigStoreConfig::in_memory(),
    ));
    (temp_dir, memory)
}

/// Build the session's compactor (no marker store) with a deterministic
/// streaming mock model so compaction never invokes a real LLM.
pub(super) fn test_compaction_config(bus: crate::bus::Bus) -> NuCompactor {
    use crate::conversation::compaction::compactor::NuCompactor;
    use rig::test_utils::MockCompletionModel;

    let turns: Vec<Vec<rig::test_utils::MockStreamEvent>> = (0..8)
        .map(|_| {
            vec![
                rig::test_utils::MockStreamEvent::Text("summary".to_string()),
                rig::test_utils::MockStreamEvent::final_response_with_default_usage(),
            ]
        })
        .collect();
    let model = MockCompletionModel::from_stream_turns(turns);
    NuCompactor::from_shared_model(
        std::sync::Arc::new(std::sync::Mutex::new(Some(model.erase()))),
        bus.clone(),
        rig_memory::CompactionSettings::default(),
        crate::conversation::compaction::compactor::resolve_model_spec(
            "openai",
            "gpt-4o",
            Some(8_000),
            Some(1_024),
            None,
        ),
    )
}

// ---------------------------------------------------------------------------
// MockResolver: AsyncPermissionResolver that always returns Allow
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub(super) struct MockResolver(pub(super) PermissionDecision);

impl AsyncPermissionResolver for MockResolver {
    fn resolve(
        &self,
        _tool_name: &str,
        _arguments: &str,
        _tool_call_id: Option<String>,
        _dispositions: &crate::bus::DispositionsTx,
        _facts: &crate::bus::FactsTx,
        _cancel: &crate::bus::CancelTx,
    ) -> impl std::future::Future<Output = PermissionDecision> + Send {
        let decision = self.0.clone();
        async move { decision }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

pub(super) fn make_turn_context<'a>(
    dyn_model: std::sync::Arc<std::sync::Mutex<rig::DynModel<rig::operation::Completion>>>,
    config: &'a Config,
    bus: crate::bus::Bus,
) -> TurnContext<'a> {
    let (temp_dir, memory) = make_compacting_memory();
    let _keep_alive = temp_dir;
    let conversation = TurnConversation {
        memory,
        conversation_id: "test-conv".to_string(),
        agent: String::new(),
        has_session: true,
        dyn_model,
        compaction: test_compaction_config(bus.clone()),
    };
    let input = TurnInput {
        prompt: "Hello".to_string(),
        preamble: None,
        augmentation: None,
        context: None,
        max_turns: None,
    };
    let tool_infra = executor::ToolInfra {
        store_latch: Default::default(),
        pending_summary: Default::default(),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        tool_server_handle: rig::tool::server::ToolServer::new().run(),
        visible_tool_definitions: vec![],
        circuit_breaker: default_circuit_breaker(),
        doom_state: default_doom_state(),
        output_repetition: default_output_repetition(),
        repetition_guard: default_repetition_guard(),
        meter: default_meter(),
        turn_usage: crate::hook::TurnUsage::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus,
        cwd: std::path::PathBuf::from("/tmp"),
    };
    TurnContext::new(conversation, input, tool_infra, config)
}

/// Wrap a `MockCompletionModel` in the shared `Arc<Mutex<DynModel<Completion>>>`
/// so the agent (built from the model) routes to the scripted model.
pub(super) fn shared_handle(
    model: MockCompletionModel,
) -> std::sync::Arc<std::sync::Mutex<rig::DynModel<rig::operation::Completion>>> {
    std::sync::Arc::new(std::sync::Mutex::new(model.erase()))
}

// ---------------------------------------------------------------------------
// The two-run turn's fixtures
// ---------------------------------------------------------------------------

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

pub(super) const CONV: &str = "conv-1";
pub(super) const SUMMARY: &str = "the older turns, summarized";
pub(super) const ANSWER: &str = "the answer to the turn";
pub(super) const FINAL: &str = "pass one's real answer";
/// The tool pass two calls to cancel the turn.
pub(super) const CANCELLING_TOOL: &str = "test_cancel_tool";

/// The spec the turn's model runs with: a 60k window, so a conversation of five
/// 40k-character turns is over its input limit less the reserve.
pub(super) fn turn_spec() -> Result<rig::catalog::ModelSpec> {
    crate::conversation::compaction::compactor::resolve_model_spec(
        "openai",
        "gpt-4o",
        Some(60_000),
        Some(1_024),
        None,
    )
    .ok_or_else(|| "openai must resolve to a registered provider id".into())
}

/// Seed the session's rig store with a conversation over the turn's limit.
pub(super) async fn seed_conversation(
    memory: &crate::conversation::state::memory::MemoryOf,
) -> Result<()> {
    seed_turns(memory, 5).await
}

/// Seed the session's rig store with `turns` messages over the turn's limit.
pub(super) async fn seed_turns(
    memory: &crate::conversation::state::memory::MemoryOf,
    turns: usize,
) -> Result<()> {
    let store = memory
        .rig_store(CONV)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, CONV)?;
    conversation.extend(
        (0..turns)
            .map(|i| crate::types::Message::user(format!("message {i} {}", "q".repeat(40_000)))),
    );
    rig_memory::save(&*store, CONV, &mut conversation)?;
    Ok(())
}

/// Every user text the stored conversation holds.
pub(super) fn user_texts(conversation: &rig::conversation::Conversation) -> Vec<String> {
    conversation
        .messages()
        .iter()
        .filter_map(|message| match &**message {
            crate::types::Message::User { content } => Some(
                content
                    .iter()
                    .filter_map(|item| match item {
                        crate::types::UserContent::Text(text) => Some(text.text.clone()),
                        _ => None,
                    })
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect()
}

/// The ids of every tool call the stored conversation holds.
pub(super) fn tool_call_ids(conversation: &rig::conversation::Conversation) -> Vec<String> {
    conversation
        .messages()
        .iter()
        .filter_map(|message| match &**message {
            crate::types::Message::Assistant(turn) => Some(
                turn.content
                    .iter()
                    .filter_map(|item| match item {
                        crate::types::AssistantContent::ToolCall(call) => Some(call.id.to_string()),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Every assistant text the stored conversation holds.
pub(super) fn assistant_texts(conversation: &rig::conversation::Conversation) -> Vec<String> {
    conversation
        .messages()
        .iter()
        .filter_map(|message| match &**message {
            crate::types::Message::Assistant(turn) => Some(
                turn.content
                    .iter()
                    .filter_map(|item| match item {
                        crate::types::AssistantContent::Text(text) => Some(text.text.clone()),
                        _ => None,
                    })
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect()
}

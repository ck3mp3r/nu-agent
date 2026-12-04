use super::*;

use crate::hook::permission_resolver::{
    AsyncPermissionResolver, PermissionDecision, PolicyPermissionResolver,
};
use crate::hook::turn_tools::TurnToolLog;
use crate::session::settle::{FactStore, SettleInput};
use crate::session::{RigStoreConfig, StoreType};
use crate::tools::authz::{PermissionsConfig, SessionGrantCache};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;
use agnt_kernel::PermissionRecord;
use agnt_storage::CallGates;

/// A resolver that allows every tool, so the turn reaches the tool instead of
/// stopping at the permission gate. The accumulator is what these tests
/// exercise, not the policy.
#[derive(Clone)]
struct AllowAllResolver;

impl AsyncPermissionResolver for AllowAllResolver {
    async fn resolve(
        &self,
        _tool_name: &str,
        _arguments: &str,
        _tool_call_id: Option<String>,
        _dispositions: &crate::bus::DispositionsTx,
        _facts: &crate::bus::FactsTx,
        _cancel: &crate::bus::CancelTx,
    ) -> PermissionDecision {
        PermissionDecision::Allow
    }
}

/// A hook chain over a scripted model, with the turn's tool log cloned out
/// before the hook moves into the agent builder — the same order the executor
/// uses.
struct ToolTurn {
    hook: HookChain<AllowAllResolver>,
    turn_tools: Arc<TurnToolLog>,
}

/// Build the hook chain a turn runs with, and clone its tool log out.
fn tool_turn(model: &MockCompletionModel) -> Result<ToolTurn> {
    let session = HookStateFixture::default()
        .with_conversation_id("turn-tools-conv")
        .with_repetition_guard(false)
        .with_model(model.clone().erase());
    let hook = build_chain(Bus::default(), AllowAllResolver, session);
    let turn_tools = hook.turn_tools();
    Ok(ToolTurn { hook, turn_tools })
}

/// Drive one turn on `hook` against `model`, with the `add` tool registered.
async fn drive_add<P: AsyncPermissionResolver>(
    hook: HookChain<P>,
    model: MockCompletionModel,
) -> Result<()> {
    let agent = rig::agent::AgentBuilder::new(model.erase())
        .add_hook(hook)
        .tool(rig::test_utils::MockAddTool)
        .build();
    let mut stream = agent.prompt("run").max_turns(16).stream();
    while stream.next().await.is_some() {}
    Ok(())
}

/// Drive one turn on `hook` against `model`, with a tool that always fails
/// with `kind` registered.
async fn drive_failing(
    hook: HookChain<AllowAllResolver>,
    model: MockCompletionModel,
    kind: rig::tool::ToolErrorKind,
) -> Result<()> {
    let agent = rig::agent::AgentBuilder::new(model.erase())
        .add_hook(hook)
        .tool(rig::test_utils::MockFailingTool::new(kind))
        .build();
    let mut stream = agent.prompt("run").max_turns(16).stream();
    while stream.next().await.is_some() {}
    Ok(())
}

/// A scripted turn whose first model call emits `call` and whose second
/// answers the tool result.
fn tool_call_turn(call: MockStreamEvent) -> MockCompletionModel {
    MockCompletionModel::from_stream_turns([
        vec![call, MockStreamEvent::final_response_with_default_usage()],
        vec![
            MockStreamEvent::Text("tool done".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ])
}

/// The turn's dispatch and its outcome leave one record carrying the call
/// identity and the settled result.
#[tokio::test]
async fn turn_tools_records_a_dispatched_call_and_its_result() -> Result<()> {
    // -- Setup & Fixtures
    let model = tool_call_turn(MockStreamEvent::tool_call(
        "tc1",
        "add",
        serde_json::json!({"x": 1, "y": 2}),
    ));
    let ToolTurn { hook, turn_tools } = tool_turn(&model)?;

    // -- Exec
    drive_add(hook, model).await?;
    let records = turn_tools.records();

    // -- Check
    assert_eq!(records.len(), 1, "one tool call must yield one record");
    assert_eq!(records[0].name.as_str(), "add");
    assert_eq!(records[0].call_id.to_string(), "tc1");
    let arguments: serde_json::Value = serde_json::from_str(&records[0].arguments)?;
    assert_eq!(
        arguments,
        serde_json::json!({"x": 1, "y": 2}),
        "the record must carry the dispatch's arguments"
    );
    assert_eq!(
        records[0].result.as_deref(),
        Some("3"),
        "the record must carry the rendered result"
    );
    assert_eq!(
        records[0].error_kind.as_deref(),
        None,
        "a successful call carries no error kind"
    );
    assert_eq!(
        records[0].status,
        Some(ToolStatus::Success),
        "the structural status is the success variant"
    );
    Ok(())
}

/// A failed tool result records the structural failure and its error kind.
#[tokio::test]
async fn turn_tools_records_a_failed_result_with_its_error_kind() -> Result<()> {
    // -- Setup & Fixtures
    let model = tool_call_turn(MockStreamEvent::tool_call(
        "tc1",
        "flaky_tool",
        serde_json::json!({}),
    ));
    let ToolTurn { hook, turn_tools } = tool_turn(&model)?;

    // -- Exec
    drive_failing(hook, model, rig::tool::ToolErrorKind::Timeout).await?;
    let records = turn_tools.records();

    // -- Check
    assert_eq!(records.len(), 1, "one tool call must yield one record");
    assert_eq!(records[0].name.as_str(), "flaky_tool");
    assert_eq!(
        records[0].success,
        Some(false),
        "a failed result must record a false success verdict"
    );
    assert_eq!(
        records[0].error_kind.as_deref(),
        Some("timeout"),
        "the record must carry the result's error kind"
    );
    assert_eq!(
        records[0].status,
        Some(ToolStatus::Failed),
        "a timeout keeps the failure class, not the cancellation one"
    );
    Ok(())
}

/// A turn that calls no tool records nothing.
#[tokio::test]
async fn turn_tools_stay_empty_when_no_tool_fires() -> Result<()> {
    // -- Setup & Fixtures
    let model = MockCompletionModel::from_stream_turns([[
        MockStreamEvent::Text("done".to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]]);
    let ToolTurn { hook, turn_tools } = tool_turn(&model)?;

    // -- Exec
    drive_add(hook, model).await?;

    // -- Check
    assert!(
        turn_tools.records().is_empty(),
        "a turn with no tool call must record nothing"
    );
    Ok(())
}

/// The policy resolver a live turn runs with when no prompt is drawn.
fn policy_resolver() -> PolicyPermissionResolver {
    PolicyPermissionResolver {
        permissions: Arc::new(PermissionsConfig::safe_defaults(false)),
        session_grants: Arc::new(std::sync::Mutex::new(SessionGrantCache::default())),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        turn_tools: None,
    }
}

/// WHEN a live turn dispatches a gated call, THE turn's record SHALL carry the
/// narration the resolver published, and settling that record SHALL write the
/// call's `call_gates` row.
#[tokio::test]
async fn turn_tools_carry_the_gate_narration_a_live_turn_settles() -> Result<()> {
    // -- Setup & Fixtures: a real chain over the real policy resolver.
    let model = tool_call_turn(MockStreamEvent::tool_call(
        "tc1",
        "add",
        serde_json::json!({"x": 1, "y": 2}),
    ));
    let session = HookStateFixture::default()
        .with_conversation_id("turn-tools-gate-conv")
        .with_repetition_guard(false)
        .with_model(model.clone().erase());
    let hook = build_chain(Bus::default(), policy_resolver(), session);
    let turn_tools = hook.turn_tools();

    // -- Exec: one live turn.
    drive_add(hook, model).await?;
    let records = turn_tools.records();

    // -- Check: the dispatch's record carries the narration the gate published.
    let [record] = records.as_slice() else {
        return Err(format!("one gated call yields one record: {records:?}").into());
    };
    let gate = record
        .gate
        .as_ref()
        .ok_or("the live gate's narration must ride the call's record")?;
    assert!(
        matches!(gate, PermissionRecord::AutoResolved { .. }),
        "the policy resolved the call without a prompt: {gate:?}"
    );

    // -- Exec: settle the turn the way the executor does.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path());
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id: "live-gate-session",
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Check: the live turn's gate facts are on disk, keyed by its call.
    let gates = CallGates::new(rig.facts_blocking()?)
        .read("live-gate-session")
        .await?;
    let [stored] = gates.as_slice() else {
        return Err(format!("a gated live call writes one row: {gates:?}").into());
    };
    assert_eq!(stored.call, record.call_id.to_string());
    assert!(
        stored.record.contains(r#""preview":null"#),
        "the facts are stored with the content stripped: {}",
        stored.record
    );
    Ok(())
}

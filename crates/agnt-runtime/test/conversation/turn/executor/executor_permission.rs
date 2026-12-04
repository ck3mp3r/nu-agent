//! Turn-scoped settlement of the gates a turn leaves open.
//!
//! The guard under test is `GateTeardown` from
//! `crate::conversation::state::permission`, held by the turn's `TurnExecutor`.
//! It settles what the turn leaves parked at its scope exit: the wrapper's
//! cancel race and the stream's grace break drop the resolver future that would
//! have settled the wait.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use agnt_kernel::PermissionRecord;
use agnt_kernel::bus::{FactRecord, OneshotTx, PermissionGate, Subscription, TryReceiveError};
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use rig::tool::server::{ToolServer, ToolServerHandle};
use rig::tool::{DynamicTool, ToolOutput};

use super::executor_test_support::*;
use super::test_utils::{MockResolver, shared_model_handle, test_config};
use super::*;
use crate::bus::{Bus, CancelTx, DispositionsTx, FactsTx, RequestCancel, StrictSubscription};
use crate::conversation::runtime::PendingPermissions;
use crate::conversation::state::permission::GateTeardown;
use crate::hook::permission_resolver::{
    AsyncPermissionResolver, InteractivePermissionResolver, PermissionDecision,
};
use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;
use crate::tools::authz::{PermissionsConfig, SessionGrantCache};

// region:    --- Fixtures

/// The gate the turn parks and a cancel takes away before anyone answers it.
const PARKED_GATE: &str = "perm-0000000000000011";

/// The tool whose call the gate guards: it never runs, because the gate it
/// waits behind is never answered.
const PENDING_TOOL: &str = "pending_tool";

// endregion: --- Fixtures

// region:    --- Support

/// A pending map with nothing parked on it.
fn empty_pending() -> PendingPermissions {
    Arc::new(StdMutex::new(HashMap::new()))
}

/// The turn's guard: the map the turn parks its gates on, plus the two concerns
/// a settlement publishes on.
fn turn_guard(pending: &PendingPermissions, bus: &Bus) -> GateTeardown {
    GateTeardown::new(
        Arc::clone(pending),
        bus.dispositions().clone(),
        bus.facts().clone(),
    )
}

/// Park one prompted call on the map, exactly as the resolver does before it
/// awaits the answer. The receiver is dropped: the wait is what a teardown
/// takes away.
fn park_gate(pending: &PendingPermissions, request_id: &str) {
    let (tx, rx) = OneshotTx::<ProtocolPermissionDecision>::channel("permission");
    drop(rx);
    lock_pending(pending).insert(request_id.to_string(), tx);
}

/// The pending map, recovered if a submitter panicked while holding it.
fn lock_pending(
    pending: &PendingPermissions,
) -> std::sync::MutexGuard<'_, HashMap<String, OneshotTx<ProtocolPermissionDecision>>> {
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Every permission record already queued on the stream.
fn permission_records(rx: &mut StrictSubscription<PermissionRecord>) -> Vec<PermissionRecord> {
    let mut records = Vec::new();
    while let Ok(record) = rx.try_recv() {
        records.push(record);
    }
    records
}

/// The request ids of `records`, each of which must be a `Cancelled` beat that
/// names no rule — a teardown knows no matched rule.
fn settled_ids(records: &[PermissionRecord]) -> Vec<&str> {
    records
        .iter()
        .map(|record| match record {
            PermissionRecord::Cancelled {
                request_id,
                rule_identity,
            } => {
                assert_eq!(rule_identity, "", "a teardown settles no rule identity");
                request_id.as_str()
            }
            other => panic!("expected a cancelled record, got {other:?}"),
        })
        .collect()
}

/// The gate facts already queued, in publication order.
fn gate_facts(rx: &mut Subscription<FactRecord>) -> Vec<PermissionGate> {
    let mut facts = Vec::new();
    while let Ok(fact) = rx.try_recv() {
        if let FactRecord::PermissionGate(gate) = fact {
            facts.push(gate);
        }
    }
    facts
}

/// A registry holding the never-completing tool, plus the definition the turn
/// advertises for it.
///
/// The gate stops the call before its body runs, so the body's pend is never
/// reached: it is the call the cancel takes away, not the body.
fn pending_tool() -> Result<(ToolServerHandle, crate::types::ToolDefinition)> {
    let handle = ToolServer::new().run();
    handle.add_dynamic_tool(DynamicTool::new(
        crate::types::ToolName::new(PENDING_TOOL)?,
        "runs until cancelled",
        serde_json::json!({}),
        move |_args| {
            Box::pin(async move {
                std::future::pending::<()>().await;
                Ok(ToolOutput::text("done"))
            })
        },
    ));
    let definition = crate::types::ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: crate::types::ToolName::new(PENDING_TOOL)?,
        description: "runs until cancelled".to_string(),
        parameters: serde_json::json!({}),
    };
    Ok((handle, definition))
}

/// A resolver that parks the gate exactly as the interactive one does, then
/// publishes the stop and waits for an answer nobody sends.
///
/// The wrapper's cancel race wins the wait and drops this future with it, so
/// the parked entry outlives the call: only a turn-scoped guard can settle it.
#[derive(Clone)]
struct ParkingResolver {
    pending: PendingPermissions,
}

impl AsyncPermissionResolver for ParkingResolver {
    fn resolve(
        &self,
        _tool_name: &str,
        _arguments: &str,
        _tool_call_id: Option<String>,
        _dispositions: &DispositionsTx,
        _facts: &FactsTx,
        cancel: &CancelTx,
    ) -> impl std::future::Future<Output = PermissionDecision> + Send {
        park_gate(&self.pending, PARKED_GATE);
        let cancel = cancel.clone();
        async move {
            let _ = cancel.request_cancel().await;
            std::future::pending::<PermissionDecision>().await
        }
    }
}

/// The resolver the turn runs with in TUI mode, over this turn's concerns.
///
/// Its gate-await runs in a task of its own, so the gate settles even when the
/// wrapper's race drops the caller's future.
fn interactive_resolver(
    pending: &PendingPermissions,
    infra: &ToolInfra,
) -> InteractivePermissionResolver {
    InteractivePermissionResolver::new(
        Arc::clone(pending),
        Arc::new(PermissionsConfig::safe_defaults(true)),
        Arc::new(StdMutex::new(SessionGrantCache::default())),
        Arc::clone(&infra.closure_registry),
        Arc::clone(&infra.mcp_registry),
        std::path::PathBuf::from("/tmp"),
    )
}

/// Run one plain turn through `executor` and return its outcome.
async fn run_turn(
    executor: &mut TurnExecutor<'_, crate::conversation::state::memory::MemoryState>,
    session_id: &str,
) -> Result<ExecuteOutcome> {
    let result = executor
        .execute(
            ExecuteInput {
                prompt: "hello".to_string(),
                preamble: None,
                augmentation: None,
                context: None,
                span: nu_protocol::Span::test_data(),
                task_id: None,
            },
            MockResolver,
            Some(session_id),
        )
        .await;
    result.map_err(|error| format!("a plain turn must be Ok: {error:?}").into())
}

// endregion: --- Support

// region:    --- Tests

/// WHEN a cancel drops the tool-call future while its gate waits, THEN the
/// turn's guard SHALL publish exactly one `Cancelled` for the parked gate and
/// set the gate fact to `Idle`, so the consumer's card clears.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_call_settles_its_parked_gate_once_at_turn_end() -> Result<()> {
    // -- Setup & Fixtures
    let config = test_config();
    let temp_dir = tempfile::tempdir()?;
    let mut memory_state = make_memory_state(&temp_dir);
    let (handle, definition) = pending_tool()?;
    // Two scripted turns: the gated call the cancel takes away, then the answer
    // the turn never reaches.
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call("tc1", PENDING_TOOL, serde_json::json!({})),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("unreachable".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let mut facts_rx = bus.facts().subscribe();
    let pending = empty_pending();
    let mut tool_infra = default_tool_infra(bus.clone());
    tool_infra.tool_server_handle = handle;
    tool_infra.visible_tool_definitions = vec![definition];
    let model = shared_model_handle(model);
    let mut executor = make_executor(&config, &mut memory_state, model, tool_infra)
        .with_gate_teardown(Some(turn_guard(&pending, &bus)));

    // -- Exec
    let outcome = executor
        .execute(
            ExecuteInput {
                prompt: format!("run {PENDING_TOOL}"),
                preamble: None,
                augmentation: None,
                context: None,
                span: nu_protocol::Span::test_data(),
                task_id: None,
            },
            ParkingResolver {
                pending: Arc::clone(&pending),
            },
            Some("test-turn-gate-cancelled"),
        )
        .await
        .map_err(|error| format!("a cancelled turn must be Ok: {error:?}"))?;
    drop(executor);

    // -- Check
    assert!(
        matches!(outcome, ExecuteOutcome::EarlyReturn(_)),
        "the stop ends the turn early"
    );
    assert_eq!(
        settled_ids(&permission_records(&mut permission_rx)),
        vec![PARKED_GATE],
        "the gate the cancel stranded settles exactly once"
    );
    assert_eq!(
        gate_facts(&mut facts_rx),
        vec![PermissionGate::Idle],
        "the card clears to idle"
    );
    assert!(
        lock_pending(&pending).is_empty(),
        "the guard drains the entry it settled"
    );
    Ok(())
}

/// WHEN the turn ends with no pending gate, THEN the guard SHALL publish no
/// permission record and no gate fact.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turn_permission_guard_publishes_nothing_for_a_turn_with_no_gate() -> Result<()> {
    // -- Setup & Fixtures
    let config = test_config();
    let temp_dir = tempfile::tempdir()?;
    let mut memory_state = make_memory_state(&temp_dir);
    let model = MockCompletionModel::from_stream_turns([[
        MockStreamEvent::Text("done".to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]]);
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let mut facts_rx = bus.facts().subscribe();
    let pending = empty_pending();
    let model = shared_model_handle(model);
    let mut executor = make_executor(
        &config,
        &mut memory_state,
        model,
        default_tool_infra(bus.clone()),
    )
    .with_gate_teardown(Some(turn_guard(&pending, &bus)));

    // -- Exec
    let outcome = run_turn(&mut executor, "test-turn-no-gate").await?;
    drop(executor);

    // -- Check
    assert!(
        matches!(outcome, ExecuteOutcome::Completed),
        "the turn completes"
    );
    assert_eq!(
        permission_records(&mut permission_rx),
        Vec::<PermissionRecord>::new(),
        "a turn with no gate publishes no permission record"
    );
    assert_eq!(
        facts_rx.try_recv(),
        Err(TryReceiveError::Empty),
        "a turn with no gate publishes no gate fact"
    );
    Ok(())
}

/// WHEN Esc confirms on the card the turn's own resolver published, THEN THE
/// resolver's task SHALL settle the gate once — the turn guard finds nothing
/// left — and the card SHALL clear to idle.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_call_settles_its_gate_through_the_resolvers_own_task() -> Result<()> {
    // -- Setup & Fixtures
    let config = test_config();
    let temp_dir = tempfile::tempdir()?;
    let mut memory_state = make_memory_state(&temp_dir);
    let (handle, definition) = pending_tool()?;
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call("tc1", PENDING_TOOL, serde_json::json!({})),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("unreachable".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let mut facts_rx = bus.facts().subscribe();
    let pending = empty_pending();
    let mut tool_infra = default_tool_infra(bus.clone());
    tool_infra.tool_server_handle = handle;
    tool_infra.visible_tool_definitions = vec![definition];
    let resolver = interactive_resolver(&pending, &tool_infra);
    let model = shared_model_handle(model);
    let mut executor = make_executor(&config, &mut memory_state, model, tool_infra)
        .with_gate_teardown(Some(turn_guard(&pending, &bus)));

    // The user's Esc on the card: the stop lands the moment the gate publishes.
    let mut trigger_rx = bus.dispositions().subscribe();
    let trigger_bus = bus.clone();
    let trigger = tokio::spawn(async move {
        while let Ok(record) = trigger_rx.recv().await {
            if matches!(record, PermissionRecord::Requested { .. }) {
                let _ = trigger_bus.cancel().request_cancel().await;
                return;
            }
        }
    });

    // -- Exec
    let outcome = executor
        .execute(
            ExecuteInput {
                prompt: format!("run {PENDING_TOOL}"),
                preamble: None,
                augmentation: None,
                context: None,
                span: nu_protocol::Span::test_data(),
                task_id: None,
            },
            resolver,
            Some("test-turn-gate-own-task"),
        )
        .await
        .map_err(|error| format!("a cancelled turn must be Ok: {error:?}"))?;
    drop(executor);
    let _ = trigger.await;

    // -- Check
    assert!(
        matches!(outcome, ExecuteOutcome::EarlyReturn(_)),
        "the stop ends the turn early"
    );
    let records = permission_records(&mut permission_rx);
    let cancelled: Vec<&str> = records
        .iter()
        .filter_map(|record| match record {
            PermissionRecord::Cancelled { request_id, .. } => Some(request_id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        cancelled.len(),
        1,
        "the resolver's task settles the gate once, so the turn guard settles nothing: {records:?}"
    );
    let facts = gate_facts(&mut facts_rx);
    assert_eq!(
        facts
            .iter()
            .filter(|gate| matches!(gate, PermissionGate::Idle))
            .count(),
        1,
        "the card clears to idle once: {facts:?}"
    );
    assert!(
        lock_pending(&pending).is_empty(),
        "the settled gate leaves no entry"
    );
    Ok(())
}

// endregion: --- Tests

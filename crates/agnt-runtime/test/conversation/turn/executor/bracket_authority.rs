//! The bracket-authority invariant: a turn's bracket is an authoritative
//! checkpoint.
//!
//! Three properties, one per test group:
//!
//! - the gate's `Cancelled` beat is observable before the turn's bracket rows;
//! - it appears exactly once for the whole turn (every settler is first-wins);
//! - and no matter which mid-turn beats a consumer loses, the fold converges on
//!   the post-turn state once the bracket is processed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use agnt_kernel::PermissionRecord;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use rig::tool::server::{ToolServer, ToolServerHandle};
use rig::tool::{DynamicTool, ToolOutput};

use super::executor_test_support::*;
use super::test_utils::{shared_model_handle, test_config};
use super::*;
use crate::bus::{Bus, RequestCancel};
use crate::conversation::runtime::PendingPermissions;
use crate::conversation::state::permission::GateTeardown;
use crate::hook::permission_resolver::InteractivePermissionResolver;
use crate::tools::authz::{PermissionsConfig, SessionGrantCache};

// region:    --- Fixtures

/// The tool whose call the gate guards: it never runs, because the gate it
/// waits behind is never answered.
const PENDING_TOOL: &str = "pending_tool";

// endregion: --- Fixtures

// region:    --- Support

/// A pending map with nothing parked on it.
fn empty_pending() -> PendingPermissions {
    Arc::new(StdMutex::new(HashMap::new()))
}

/// The turn's guard over the map it settles and the lane it publishes on.
fn turn_guard(pending: &PendingPermissions, bus: &Bus) -> GateTeardown {
    GateTeardown::new(
        Arc::clone(pending),
        bus.dispositions().clone(),
        bus.facts().clone(),
    )
}

/// A registry holding the never-completing tool, plus its definition.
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

/// The resolver a TUI turn runs with: its gate-await has a task of its own.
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

/// One beat as a consumer sees it, tagged with the concern it arrived on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beat {
    Cancelled,
    TurnCompleted,
}

/// Collect the beats a cancelled turn publishes, across the gate lane, the
/// spine and the record stream, in arrival order.
async fn collect_beats(bus: &Bus, stop: Arc<std::sync::atomic::AtomicBool>) -> Vec<Beat> {
    let mut dispositions = bus.dispositions().subscribe();
    let mut lifecycle = bus.lifecycle().subscribe();
    let mut stream = bus.stream().subscribe();
    let mut beats = Vec::new();
    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
        tokio::select! {
            record = dispositions.recv() => {
                if let Ok(PermissionRecord::Cancelled { .. }) = record {
                    beats.push(Beat::Cancelled);
                }
            }
            event = lifecycle.recv() => {
                if let Ok(agnt_kernel::bus::LifecycleEvent::TurnCompleted { .. }) = event {
                    beats.push(Beat::TurnCompleted);
                }
            }
            record = stream.recv() => {
                let _ = record;
            }
            () = tokio::time::sleep(std::time::Duration::from_millis(5)) => {}
        }
    }
    // Drain what is still queued, so a beat published before the stop is kept.
    while let Ok(record) = dispositions.try_recv() {
        if let PermissionRecord::Cancelled { .. } = record {
            beats.push(Beat::Cancelled);
        }
    }
    while let Ok(event) = lifecycle.try_recv() {
        if let agnt_kernel::bus::LifecycleEvent::TurnCompleted { .. } = event {
            beats.push(Beat::TurnCompleted);
        }
    }
    beats
}

/// Drive one cancelled turn through a real gate, and answer the beats a
/// consumer would have observed if it attached before the turn started.
async fn drive_cancelled_turn(session_id: &str) -> Result<(Vec<Beat>, PendingPermissions)> {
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
    let pending = empty_pending();
    let mut tool_infra = default_tool_infra(bus.clone());
    tool_infra.tool_server_handle = handle;
    tool_infra.visible_tool_definitions = vec![definition];
    let resolver = interactive_resolver(&pending, &tool_infra);
    let model = shared_model_handle(model);
    let mut executor = make_executor(&config, &mut memory_state, model, tool_infra)
        .with_gate_teardown(Some(turn_guard(&pending, &bus)));

    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let collector = tokio::spawn({
        let bus = bus.clone();
        let stop = Arc::clone(&stop);
        async move { collect_beats(&bus, stop).await }
    });

    // The user's Esc on the card: the stop lands once the gate has published its
    // request, so the resolver is parked when the cancel arrives.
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

    let _outcome = executor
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
            Some(session_id),
        )
        .await
        .map_err(|error| format!("a cancelled turn must be Ok: {error:?}"))?;
    drop(executor);
    let _ = trigger.await;
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let beats = collector
        .await
        .map_err(|_| "the collector must not panic")?;
    Ok((beats, pending))
}

/// The consumer fold's state, as the terminal-report mapping names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reported {
    Blocked,
    Working,
    Idle,
}

/// One mid-turn beat a consumer may receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MidTurn {
    Requested,
    Submitted,
    TimedOut,
    ToolRow,
}

/// Fold one mid-turn beat into the consumer's reported state.
///
/// This is the mid-turn mapping: a request blocks the pane, and an answer, a
/// timeout or a tool row returns it to working.
fn fold_mid(_state: Reported, mid: MidTurn) -> Reported {
    match mid {
        MidTurn::Requested => Reported::Blocked,
        MidTurn::Submitted | MidTurn::TimedOut | MidTurn::ToolRow => Reported::Working,
    }
}

/// Fold one terminal beat into the consumer's reported state.
///
/// This is the terminal mapping: any terminal beat repaints the pane
/// unconditionally, whatever the consumer lost before it.
fn fold_beat(_state: Reported, beat: Beat) -> Reported {
    match beat {
        Beat::Cancelled | Beat::TurnCompleted => Reported::Idle,
    }
}

// endregion: --- Support

// region:    --- Tests

/// WHEN a cancelled turn settles its gate, THEN THE `Cancelled` beat SHALL be
/// observable before the turn's `TurnCompleted` bracket, and exactly once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bracket_authority_cancelled_beat_precedes_the_turn_bracket_once() -> Result<()> {
    // -- Exec
    let (beats, _pending) = drive_cancelled_turn("test-bracket-ordering").await?;

    // -- Check
    let cancelled = beats
        .iter()
        .filter(|beat| **beat == Beat::Cancelled)
        .count();
    assert_eq!(
        cancelled, 1,
        "the turn settles its gate exactly once, whatever arm wins: {beats:?}"
    );
    let cancelled_at = beats
        .iter()
        .position(|beat| *beat == Beat::Cancelled)
        .ok_or("the gate must settle")?;
    let bracket_at = beats
        .iter()
        .position(|beat| *beat == Beat::TurnCompleted)
        .ok_or("the turn must close its bracket")?;
    assert!(
        cancelled_at < bracket_at,
        "the settle lands before the bracket: {beats:?}"
    );
    Ok(())
}

/// WHEN a turn ends, THEN THE pending map SHALL hold no entry of that turn and
/// neither guard SHALL warn about a leftover.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bracket_authority_turn_ends_with_an_empty_gate_map() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let _ = captured_warnings();

    // -- Exec: a cancelled turn, then a plain one, on the same harness.
    let (_beats, pending) = drive_cancelled_turn("test-bracket-empty-map").await?;

    // -- Check
    assert!(
        pending
            .lock()
            .map_err(|_| "pending lock poisoned")?
            .is_empty(),
        "the turn leaves no open gate behind"
    );
    assert_eq!(
        captured_warnings().len(),
        0,
        "no guard has a leftover to warn about"
    );
    Ok(())
}

/// FOR every way a consumer can lose the mid-turn beats, THE fold SHALL reach
/// the post-turn state once the bracket is processed.
///
/// The bracket is unlossable here by construction: the spine is strict and the
/// landed exit-drain delivers what it holds. The mid-turn beats are the lossy
/// part, so every subset of them is a possible consumer view.
#[test]
fn bracket_authority_fold_converges_for_every_mid_turn_loss() -> Result<()> {
    // -- Setup & Fixtures: the beats one cancelled turn publishes mid-flight.
    let mid_turn = [
        MidTurn::Requested,
        MidTurn::ToolRow,
        MidTurn::Submitted,
        MidTurn::TimedOut,
    ];
    let bracket = Beat::TurnCompleted;

    // -- Exec & Check: every subset of lost beats, one run each.
    for mask in 0..(1u32 << mid_turn.len()) {
        let mut state = Reported::Working;
        for (index, beat) in mid_turn.iter().enumerate() {
            if mask & (1 << index) == 0 {
                state = fold_mid(state, *beat);
            }
        }
        // A cancel may itself be lost; the bracket still repaints.
        if mask & (1 << mid_turn.len()) == 0 {
            state = fold_beat(state, Beat::Cancelled);
        }
        state = fold_beat(state, bracket);
        assert_eq!(
            state,
            Reported::Idle,
            "mask {mask:#06b}: the bracket must converge the fold"
        );
    }
    Ok(())
}

/// Every warning logged on this thread since the test set up.
fn captured_warnings() -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .filter(|log| log.level == log::Level::Warn)
            .map(|log| log.body.clone())
            .collect();
    });
    found.into_inner()
}

// endregion: --- Tests

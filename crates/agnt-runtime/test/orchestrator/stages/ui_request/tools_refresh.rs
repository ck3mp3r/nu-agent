//! The Tools panel open: the concurrent request lane, its fresh router read, its
//! bookkeeping, and its abandonment.

use super::*;

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};

use crate::conversation::turn::TurnEnd;
use crate::orchestrator::{CommandRouter, NoAgentSwitchHook};
use crate::protocol::McpManagement;
use crate::protocol::ToolPermissionSnapshot;
use crate::protocol::contracts::CoreRuntime;
use crate::protocol::model_switching::ModelSwitching;
use crate::session::management::{SessionPersistence, SessionState};

// ---------------------------------------------------------------------------
// Dispatch and bookkeeping
// ---------------------------------------------------------------------------

/// WHEN a surface publishes `UiRequest::RefreshToolsPanel`, THE ui-request stage
/// SHALL send it to the worker as a `HandleUiRequest` command and SHALL keep it
/// pending until its answer lands.
#[tokio::test]
async fn test_tools_panel_request_dispatched() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(UiRequest::RefreshToolsPanel, &mut ctx)
        .await;

    // -- Check
    match recv_command(p.worker_rx) {
        Some(WorkerCommand::HandleUiRequest {
            request: UiRequest::RefreshToolsPanel,
            ..
        }) => {}
        _ => return Err("the open must reach the worker as a HandleUiRequest".into()),
    }
    assert!(p.stage.has_pending(), "the dispatched open stays pending");
    Ok(())
}

/// IF the worker channel is closed, THEN THE ui-request stage SHALL publish
/// nothing: the panel keeps the fresh cycle and stays empty until a fact lands.
#[tokio::test]
async fn test_tools_panel_request_dispatched_closed_channel_publishes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let _ = p.worker_rx.take();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(UiRequest::RefreshToolsPanel, &mut ctx)
        .await;

    // -- Check
    assert!(
        take_facts(p.facts_rx).is_empty(),
        "a closed worker channel fills the panel with no fact"
    );
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "a closed worker channel narrates nothing"
    );
    assert!(!p.stage.has_pending(), "an undelivered open is not pending");
    Ok(())
}

/// WHEN a `ToolsPanel` response is folded, THEN THE ui-request stage SHALL
/// remove the pending opens AND SHALL publish one `ToolPermissions` fact
/// carrying the response's rows.
#[tokio::test]
async fn test_tools_panel_response_fact() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let rows = vec![row("read", ToolPermissionAction::Allow, true)];
    for _ in 0..2 {
        let mut ctx = make_ctx(
            p.worker_tx,
            p.blocking_tx,
            p.concurrent_tx,
            p.bus,
            p.ctx_state,
        );
        p.stage
            .handle_incoming(UiRequest::RefreshToolsPanel, &mut ctx)
            .await;
        let _ = recv_command(p.worker_rx).ok_or("each open reaches the worker")?;
    }
    assert!(p.stage.has_pending(), "both opens wait for their answer");

    // -- Exec
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_concurrent_response(
            UiRequestResponse::ToolsPanel { rows: rows.clone() },
            &mut ctx,
        )
        .await;

    // -- Check
    let facts = take_facts(p.facts_rx);
    assert_eq!(
        facts,
        vec![FactRecord::ToolPermissions { rows }],
        "one fact carries the response's rows and nothing else is published"
    );
    assert!(
        !p.stage.has_pending(),
        "the answered open leaves no entry pending"
    );
    Ok(())
}

/// WHEN quit abandons a pending open, THEN THE ui-request stage SHALL drop it
/// without a substitute response and without narration.
#[tokio::test]
async fn test_tools_panel_abandoned_without_substitute() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(UiRequest::RefreshToolsPanel, &mut ctx)
        .await;
    let _ = recv_command(p.worker_rx).ok_or("the open reaches the worker")?;
    assert!(p.stage.has_pending(), "the unanswered open is pending");

    // -- Exec
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage.abandon_unanswered(&mut ctx).await;

    // -- Check
    assert!(
        recv_concurrent(p.concurrent_rx).is_none(),
        "an abandoned open substitutes nothing on the concurrent lane"
    );
    assert!(
        recv_blocking(p.blocking_rx).is_none(),
        "an abandoned open substitutes nothing on the blocking lane"
    );
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "the abandonment narrates nothing"
    );
    assert!(!p.stage.has_pending(), "no abandoned open stays pending");
    Ok(())
}

// ---------------------------------------------------------------------------
// The concurrent contract mid-turn
// ---------------------------------------------------------------------------

/// WHILE a turn is running, WHEN a surface publishes `RefreshToolsPanel`, THEN
/// THE ui-request stage SHALL dispatch it at once, SHALL leave the turn
/// untouched, and SHALL fold the answer into the fact once it arrives.
#[tokio::test]
async fn test_tools_panel_concurrent_served() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.worker_active = true;
    let rows = vec![row("read", ToolPermissionAction::Ask, false)];

    // -- Exec
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(UiRequest::RefreshToolsPanel, &mut ctx)
        .await;
    let dispatched = recv_command(p.worker_rx)
        .ok_or("a mid-turn open reaches the worker without waiting for the turn")?;
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_concurrent_response(
            UiRequestResponse::ToolsPanel { rows: rows.clone() },
            &mut ctx,
        )
        .await;

    // -- Check
    assert!(
        matches!(
            dispatched,
            WorkerCommand::HandleUiRequest {
                request: UiRequest::RefreshToolsPanel,
                ..
            }
        ),
        "the command the worker took is the panel refresh"
    );
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "a concurrent open queues behind nothing and warns nothing"
    );
    assert!(
        take_facts(p.facts_rx).contains(&FactRecord::ToolPermissions { rows }),
        "the answer fills the open panel"
    );
    assert!(
        !p.stage.has_pending(),
        "the answered open is no longer pending"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The router's fresh read
// ---------------------------------------------------------------------------

/// WHEN the router serves a `RefreshToolsPanel`, THEN THE router SHALL read
/// `tool_permission_snapshot()` at serve time and SHALL answer with those rows;
/// two opens with a state change between them answer differently.
#[tokio::test]
async fn test_tools_panel_router_fresh() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = ToolsSnapshotRuntime {
        snapshot: vec![row("read", ToolPermissionAction::Allow, true)],
    };
    let (response_tx, mut response_rx) = mpsc::channel(4);

    // -- Exec
    CommandRouter::dispatch_ui_request(
        UiRequest::RefreshToolsPanel,
        &mut runtime,
        &None::<NoAgentSwitchHook>,
        response_tx.clone(),
    )
    .await;
    let first = response_rx
        .try_recv()
        .map_err(|_| "the first open must be answered")?;
    runtime.snapshot = vec![
        row("read", ToolPermissionAction::Allow, true),
        row("write", ToolPermissionAction::Deny, false),
    ];
    CommandRouter::dispatch_ui_request(
        UiRequest::RefreshToolsPanel,
        &mut runtime,
        &None::<NoAgentSwitchHook>,
        response_tx,
    )
    .await;
    let second = response_rx
        .try_recv()
        .map_err(|_| "the second open must be answered")?;

    // -- Check
    match first {
        UiRequestResponse::ToolsPanel { rows } => assert_eq!(
            rows,
            vec![row("read", ToolPermissionAction::Allow, true)],
            "the first answer carries the snapshot of its serve time"
        ),
        other => return Err(format!("the answer must be the tools panel: {other:?}").into()),
    }
    match second {
        UiRequestResponse::ToolsPanel { rows } => assert_eq!(
            rows,
            vec![
                row("read", ToolPermissionAction::Allow, true),
                row("write", ToolPermissionAction::Deny, false),
            ],
            "the second answer reflects the change between the two opens"
        ),
        other => return Err(format!("the answer must be the tools panel: {other:?}").into()),
    }
    Ok(())
}

// region:    --- Test Support

/// One kernel panel row, as a fixture names it.
fn row(name: &str, action: ToolPermissionAction, visible: bool) -> ToolPermissionRow {
    ToolPermissionRow {
        name: name.to_string(),
        action,
        visible,
    }
}

/// A runtime whose catalog the fixture controls, so a state change between two
/// serves is observable.
struct ToolsSnapshotRuntime {
    snapshot: Vec<ToolPermissionRow>,
}

impl CoreRuntime for ToolsSnapshotRuntime {
    async fn execute_turn(
        &mut self,
        _prompt: String,
        _context: Option<String>,
        _task_id: Option<String>,
    ) -> TurnEnd {
        TurnEnd::Completed {
            value: serde_json::Value::Null,
        }
    }
}

impl McpManagement for ToolsSnapshotRuntime {}

impl ModelSwitching for ToolsSnapshotRuntime {
    async fn switch_model(
        &mut self,
        _model_spec: &str,
    ) -> core::result::Result<(String, Option<u64>), String> {
        Err("model switching not supported".to_string())
    }

    async fn switch_agent(&mut self, _agent_name: &str) -> core::result::Result<String, String> {
        Err("agent switch not supported".to_string())
    }

    fn active_model_identity(&self) -> String {
        "unknown/unknown".to_string()
    }

    fn max_context_tokens(&self) -> Option<u64> {
        None
    }
}

impl SessionState for ToolsSnapshotRuntime {}
impl SessionPersistence for ToolsSnapshotRuntime {}

impl ToolPermissionSnapshot for ToolsSnapshotRuntime {
    fn tool_permission_snapshot(&self) -> Vec<ToolPermissionRow> {
        self.snapshot.clone()
    }
}

// endregion: --- Test Support

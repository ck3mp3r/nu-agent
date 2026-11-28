use super::*;

use crate::bus::{ControlCommand, SharedUiAction};
use crate::orchestrator::stages::slash::SlashStage;

// ---------------------------------------------------------------------------
// Surface lanes arriving while a turn is running
// ---------------------------------------------------------------------------

/// WHEN the surface submits a prompt while an externally-owned turn runs, THE
/// submit_prompt function SHALL hold it and start no turn.
///
/// This is the one intake that did not consult the worker: a prompt typed while
/// a peer's turn ran reached `slash.handle` and started a second turn beside the
/// one already in flight.
#[tokio::test]
async fn prompt_submitted_during_an_external_turn_is_held() -> Result<()> {
    // -- Setup & Fixtures: a turn the surface never submitted owns the worker.
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_result_rx,
        blocking_tx,
        mut blocking_response_rx,
        concurrent_tx,
        mut concurrent_response_rx,
        mut control_rx,
        mut lifecycle_rx,
        mut task_cancel_rx,
        bus,
        mut ctx_state,
        ..
    } = h;
    ctx_state.worker_active = true;
    let mut slash = MockSlash::new();
    let mut permission = MockPermission::new();
    let mut ui_request = MockUiRequest::new();
    let mut session = MockSession::new();
    let mut ctx = make_ctx(
        &worker_tx,
        &blocking_tx,
        &concurrent_tx,
        &bus,
        &mut ctx_state,
    );

    // -- Exec
    event_tx
        .send(OrchestratorEvent::PromptSubmitted {
            text: "hello".to_string(),
        })
        .await
        .map_err(|_| "the event channel should be open")?;
    // The event lane is ordered, so the prompt folds before the close, and the
    // closed lane is the exit a loop that owes no quit takes.
    drop(event_tx);
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        run_orchestrator_loop(
            event_rx,
            make_sources(
                &mut worker_result_rx,
                &mut blocking_response_rx,
                &mut concurrent_response_rx,
                &mut control_rx,
                &mut lifecycle_rx,
                &mut task_cancel_rx,
            ),
            Stages {
                slash: &mut slash,
                permission: &mut permission,
                ui_request: &mut ui_request,
                session: &mut session,
            },
            &mut ctx,
        ),
    )
    .await
    .map_err(|_| "the orchestrator loop should exit")?;

    // -- Check: the prompt is held, so no turn started beside the running one.
    assert!(result.is_ok());
    assert!(
        slash.handle_calls.is_empty(),
        "a prompt submitted while a turn runs must not start a second turn"
    );
    Ok(())
}

/// WHEN the surface submits a command while an externally-owned turn runs, THE
/// engine's `CommandSubmitted` arm SHALL hand it to the slash stage at once.
///
/// A command owns no turn: it queues the effect it names and says so, so the
/// stage must see it during the running turn — that is what carries the `/new`
/// deferral notice and opens a panel on the keypress.
#[tokio::test]
async fn command_submitted_during_an_external_turn_is_passed_through() -> Result<()> {
    // -- Setup & Fixtures: the same running turn, and a command behind it.
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_result_rx,
        blocking_tx,
        mut blocking_response_rx,
        concurrent_tx,
        mut concurrent_response_rx,
        mut control_rx,
        mut lifecycle_rx,
        mut task_cancel_rx,
        bus,
        mut ctx_state,
        ..
    } = h;
    ctx_state.worker_active = true;
    let mut slash = MockSlash::new();
    let mut permission = MockPermission::new();
    let mut ui_request = MockUiRequest::new();
    let mut session = MockSession::new();
    let mut ctx = make_ctx(
        &worker_tx,
        &blocking_tx,
        &concurrent_tx,
        &bus,
        &mut ctx_state,
    );

    // -- Exec
    event_tx
        .send(OrchestratorEvent::CommandSubmitted {
            text: "/new".to_string(),
        })
        .await
        .map_err(|_| "the event channel should be open")?;
    drop(event_tx);
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        run_orchestrator_loop(
            event_rx,
            make_sources(
                &mut worker_result_rx,
                &mut blocking_response_rx,
                &mut concurrent_response_rx,
                &mut control_rx,
                &mut lifecycle_rx,
                &mut task_cancel_rx,
            ),
            Stages {
                slash: &mut slash,
                permission: &mut permission,
                ui_request: &mut ui_request,
                session: &mut session,
            },
            &mut ctx,
        ),
    )
    .await
    .map_err(|_| "the orchestrator loop should exit")?;

    // -- Check: the stage saw the command while the turn still owned the worker.
    assert!(result.is_ok());
    assert_eq!(
        slash.handle_calls,
        vec!["/new".to_string()],
        "a command submitted while a turn runs must reach the stage at once"
    );
    Ok(())
}

/// WHEN a panel command arrives while an externally-owned turn runs, THE stage
/// SHALL ask the surface to open that panel before the turn ends.
///
/// The panel is a read-only command: it owns no turn, so the running turn is no
/// reason to make the user wait for it.
#[tokio::test]
async fn panel_command_during_an_external_turn_opens_the_panel_at_once() -> Result<()> {
    // -- Setup & Fixtures: the running turn, and the real stage behind the loop.
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_result_rx,
        blocking_tx,
        mut blocking_response_rx,
        concurrent_tx,
        mut concurrent_response_rx,
        mut control_rx,
        mut lifecycle_rx,
        mut task_cancel_rx,
        bus,
        mut ctx_state,
        ..
    } = h;
    ctx_state.worker_active = true;
    let mut panel_rx = bus.control().subscribe();
    let mut slash = SlashStage;
    let mut permission = MockPermission::new();
    let mut ui_request = MockUiRequest::new();
    let mut session = MockSession::new();
    let mut ctx = make_ctx(
        &worker_tx,
        &blocking_tx,
        &concurrent_tx,
        &bus,
        &mut ctx_state,
    );

    // -- Exec
    event_tx
        .send(OrchestratorEvent::CommandSubmitted {
            text: "/models".to_string(),
        })
        .await
        .map_err(|_| "the event channel should be open")?;
    drop(event_tx);
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        run_orchestrator_loop(
            event_rx,
            make_sources(
                &mut worker_result_rx,
                &mut blocking_response_rx,
                &mut concurrent_response_rx,
                &mut control_rx,
                &mut lifecycle_rx,
                &mut task_cancel_rx,
            ),
            Stages {
                slash: &mut slash,
                permission: &mut permission,
                ui_request: &mut ui_request,
                session: &mut session,
            },
            &mut ctx,
        ),
    )
    .await
    .map_err(|_| "the orchestrator loop should exit")?;

    // -- Check: the panel was requested during the turn, which never ended.
    assert!(result.is_ok());
    let mut panels = Vec::new();
    while let Ok(event) = panel_rx.try_recv() {
        if let ControlCommand::SharedUiAction { action } = event {
            panels.push(action);
        }
    }
    assert_eq!(
        panels,
        vec![SharedUiAction::Models],
        "a panel command must open its panel while the turn still runs"
    );
    assert!(
        ctx_state.worker_active,
        "a panel command starts no turn and ends none"
    );
    Ok(())
}

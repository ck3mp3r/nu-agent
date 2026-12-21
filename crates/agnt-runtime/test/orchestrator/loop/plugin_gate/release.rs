//! How the wait ends: the gate gives up at its timeout, and a landed host is
//! read once — its closed hand logs no failure.

use super::*;

use std::time::Duration;

use crate::bus::NarrationEvent;
use crate::orchestrator::SourceChannels;
use crate::orchestrator::external::NoExternalTaskStore;
use crate::orchestrator::submit_gate::{PLUGIN_GATE_TIMEOUT, SubmitGate};
use crate::plugin::PluginHost;

/// WHEN the session's plugin load wedges past the gate timeout, THEN the loop
/// SHALL say so and SHALL run the prompt it held: the input is never held for a
/// load that has not landed.
#[tokio::test(start_paused = true)]
async fn plugin_gate_releases_a_wedged_load_at_the_timeout() -> Result<()> {
    // -- Setup & Fixtures
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_rx,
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
    ctx_state.plugin_gate = SubmitGate::pending();
    // The load never lands: the test keeps the sender alive and sends nothing.
    let (load_tx, load_rx) = mpsc::channel::<PluginHost>(1);
    let mut narration_rx = bus.narration().subscribe();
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

    let driver = async {
        event_tx
            .send(OrchestratorEvent::PromptSubmitted {
                text: "hello".to_string(),
            })
            .await
            .map_err(|_| "the prompt should reach the loop")?;
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert!(
            worker_rx
                .as_mut()
                .ok_or("worker_rx present")?
                .try_recv()
                .is_err(),
            "the prompt must wait for the load before the gate gives up"
        );

        // -- Exec: the wait passes the gate's deadline.
        tokio::time::advance(PLUGIN_GATE_TIMEOUT + Duration::from_millis(1)).await;
        tokio::time::sleep(Duration::from_millis(1)).await;

        // -- Check: the prompt runs and the warning names the wait.
        match recv_worker_command(&mut worker_rx, "the released prompt").await? {
            WorkerCommand::ExecuteTurn { prompt, .. } => {
                assert_eq!(
                    prompt, "hello",
                    "the held prompt must run when the gate gives up"
                );
            }
            _ => return Err("the gate must release the prompt at the timeout".into()),
        }
        let mut warnings = Vec::new();
        while let Ok(event) = narration_rx.try_recv() {
            if let NarrationEvent::SystemMessage { text, .. } = event {
                warnings.push(text);
            }
        }
        assert!(
            warnings.iter().any(|text| text.contains("still loading")),
            "the gate must say the plugins are still loading: {warnings:?}"
        );
        drop(load_tx);
        drop(event_tx);
        Ok::<_, Box<dyn std::error::Error>>(())
    };

    let sources = SourceChannels::<NoExternalTaskStore> {
        worker_result_rx: &mut worker_result_rx,
        blocking_response_rx: &mut blocking_response_rx,
        concurrent_response_rx: &mut concurrent_response_rx,
        control_rx: &mut control_rx,
        lifecycle_rx: &mut lifecycle_rx,
        task_cancel_rx: task_cancel_rx.take(),
        external_task_rx: None,
        external_completion_rx: None,
        mcp_connect_rx: None,
        plugin_load_rx: Some(load_rx),
        external_task_store: None,
    };
    let (result, driven) = tokio::join!(
        run_orchestrator_loop(
            event_rx,
            sources,
            Stages {
                slash: &mut slash,
                permission: &mut permission,
                ui_request: &mut ui_request,
                session: &mut session,
            },
            &mut ctx,
        ),
        driver
    );

    // -- Check
    result.map_err(|e| format!("the loop should end cleanly: {e}"))?;
    driven?;
    Ok(())
}

/// WHEN the session's plugin load lands its host, THEN the loop SHALL read the
/// hand once: the closed channel behind it is never read again, so the run logs
/// no "ended without its host" warning on the success path.
#[tokio::test]
async fn plugin_gate_logs_no_missing_host_warning_after_the_host_lands() -> Result<()> {
    // -- Setup & Fixtures
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_rx,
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
    ctx_state.plugin_gate = SubmitGate::pending();
    let (load_tx, load_rx) = mpsc::channel::<PluginHost>(1);
    // Held for the whole body: the other capture test waits its turn.
    let _turn = capture_logs().await;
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

    let driver = async {
        // -- Exec: the host lands, and the load drops its hand behind it.
        load_tx
            .send(plugin_host()?)
            .await
            .map_err(|_| "the host should reach the loop")?;
        drop(load_tx);
        match recv_worker_command(&mut worker_rx, "the plugin host").await? {
            WorkerCommand::InstallPluginHost(_) => {}
            _ => return Err("the landed host must reach the worker as the install".into()),
        }
        // The loop turns on after the install, so the prompt the gate held runs
        // and the select comes round again on the hand the load closed.
        event_tx
            .send(OrchestratorEvent::PromptSubmitted {
                text: "hello".to_string(),
            })
            .await
            .map_err(|_| "the prompt should reach the loop")?;
        match recv_worker_command(&mut worker_rx, "the held prompt").await? {
            WorkerCommand::ExecuteTurn { prompt, .. } => {
                assert_eq!(
                    prompt, "hello",
                    "the prompt the gate held must run as submitted"
                );
            }
            _ => return Err("the held prompt must dispatch once the host landed".into()),
        }
        // One more idle cycle: a receiver still held would answer on the closed
        // hand here, before the loop is asked to stop.
        tokio::time::sleep(Duration::from_millis(50)).await;

        // -- Check: the success path logged no missing-host warning.
        let logged = captured_logs();
        assert!(
            !logged
                .iter()
                .any(|line| line.contains("ended without its host")),
            "a landed host must log no missing-host warning: {logged:?}"
        );
        drop(event_tx);
        Ok::<_, Box<dyn std::error::Error>>(())
    };

    let sources = SourceChannels::<NoExternalTaskStore> {
        worker_result_rx: &mut worker_result_rx,
        blocking_response_rx: &mut blocking_response_rx,
        concurrent_response_rx: &mut concurrent_response_rx,
        control_rx: &mut control_rx,
        lifecycle_rx: &mut lifecycle_rx,
        task_cancel_rx: task_cancel_rx.take(),
        external_task_rx: None,
        external_completion_rx: None,
        mcp_connect_rx: None,
        plugin_load_rx: Some(load_rx),
        external_task_store: None,
    };
    let (result, driven) = tokio::join!(
        run_orchestrator_loop(
            event_rx,
            sources,
            Stages {
                slash: &mut slash,
                permission: &mut permission,
                ui_request: &mut ui_request,
                session: &mut session,
            },
            &mut ctx,
        ),
        driver
    );

    // -- Check
    result.map_err(|e| format!("the loop should end cleanly: {e}"))?;
    driven?;
    Ok(())
}

/// WHEN the session's plugin load ends without its host, THEN the loop SHALL name
/// that once and SHALL open the gate: the prompt it held runs, and the closed
/// hand is read no further.
#[tokio::test]
async fn plugin_gate_logs_the_missing_host_once_and_opens_the_gate() -> Result<()> {
    // -- Setup & Fixtures
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_rx,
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
    ctx_state.plugin_gate = SubmitGate::pending();
    let (load_tx, load_rx) = mpsc::channel::<PluginHost>(1);
    // Held for the whole body: the other capture test waits its turn.
    let _turn = capture_logs().await;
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

    let driver = async {
        event_tx
            .send(OrchestratorEvent::PromptSubmitted {
                text: "hello".to_string(),
            })
            .await
            .map_err(|_| "the prompt should reach the loop")?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(
            worker_rx
                .as_mut()
                .ok_or("worker_rx present")?
                .try_recv()
                .is_err(),
            "the prompt must wait while the load is in flight"
        );

        // -- Exec: the load ends without leaving a host.
        drop(load_tx);

        // -- Check: the gate opens and the prompt it held runs.
        match recv_worker_command(&mut worker_rx, "the released prompt").await? {
            WorkerCommand::ExecuteTurn { prompt, .. } => {
                assert_eq!(
                    prompt, "hello",
                    "the held prompt must run once the load ended"
                );
            }
            _ => return Err("the held prompt must dispatch once the load ended".into()),
        }
        // One more idle cycle: a receiver still held would answer on the closed
        // hand here and name the missing host again.
        tokio::time::sleep(Duration::from_millis(50)).await;

        // -- Check: the missing host is named exactly once.
        let logged = captured_logs();
        let named: Vec<&String> = logged
            .iter()
            .filter(|line| line.contains("the plugin load ended without its host"))
            .collect();
        assert_eq!(
            named.len(),
            1,
            "a load that ends without its host must name it once: {logged:?}"
        );
        drop(event_tx);
        Ok::<_, Box<dyn std::error::Error>>(())
    };

    let sources = SourceChannels::<NoExternalTaskStore> {
        worker_result_rx: &mut worker_result_rx,
        blocking_response_rx: &mut blocking_response_rx,
        concurrent_response_rx: &mut concurrent_response_rx,
        control_rx: &mut control_rx,
        lifecycle_rx: &mut lifecycle_rx,
        task_cancel_rx: task_cancel_rx.take(),
        external_task_rx: None,
        external_completion_rx: None,
        mcp_connect_rx: None,
        plugin_load_rx: Some(load_rx),
        external_task_store: None,
    };
    let (result, driven) = tokio::join!(
        run_orchestrator_loop(
            event_rx,
            sources,
            Stages {
                slash: &mut slash,
                permission: &mut permission,
                ui_request: &mut ui_request,
                session: &mut session,
            },
            &mut ctx,
        ),
        driver
    );

    // -- Check
    result.map_err(|e| format!("the loop should end cleanly: {e}"))?;
    driven?;
    Ok(())
}

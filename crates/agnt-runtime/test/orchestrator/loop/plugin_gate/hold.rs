//! What the gate holds: the prompt lane waits for the load, the command lane
//! never does.

use super::*;

use std::time::Duration;

use crate::bus::ControlCommand;
use crate::orchestrator::SourceChannels;
use crate::orchestrator::external::NoExternalTaskStore;
use crate::orchestrator::submit_gate::SubmitGate;
use crate::plugin::PluginHost;
use agnt_kernel::bus::SharedUiAction;

/// WHEN a prompt is submitted while the session's plugins load, THEN the loop
/// SHALL hold it, and SHALL dispatch it only after the host has landed and the
/// install has reached the worker.
#[tokio::test]
async fn plugin_gate_holds_a_prompt_until_the_host_lands() -> Result<()> {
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
            "a prompt submitted while the plugins load must dispatch no turn"
        );

        // -- Exec: the host lands.
        load_tx
            .send(plugin_host()?)
            .await
            .map_err(|_| "the host should reach the loop")?;

        // -- Check: the install reaches the worker, then the held prompt runs.
        match recv_worker_command(&mut worker_rx, "the plugin host").await? {
            WorkerCommand::InstallPluginHost(_) => {}
            _ => return Err("the landed host must reach the worker as the install".into()),
        }
        match recv_worker_command(&mut worker_rx, "the held prompt").await? {
            WorkerCommand::ExecuteTurn { prompt, .. } => {
                assert_eq!(
                    prompt, "hello",
                    "the prompt the gate held must run as submitted"
                );
            }
            _ => return Err("the held prompt must dispatch once the host landed".into()),
        }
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

/// WHILE the session's plugins load, WHEN the surface runs a slash command,
/// THEN the command SHALL take effect at once: the gate holds the prompt lane
/// and never the command lane.
#[tokio::test]
async fn plugin_gate_leaves_the_command_lane_open() -> Result<()> {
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
    let (_load_tx, load_rx) = mpsc::channel::<PluginHost>(1);
    // The driver reads the control intake on its own subscription: the loop's
    // source holds its own.
    let mut actions_rx = bus.control().subscribe();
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
        // -- Exec: a command the surface classifies as one arrives mid-load.
        event_tx
            .send(OrchestratorEvent::CommandSubmitted {
                text: "/plugins".to_string(),
            })
            .await
            .map_err(|_| "the command should reach the loop")?;

        // -- Check: the panel request is published, and no turn runs.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        let mut actions = Vec::new();
        while tokio::time::Instant::now() < deadline && !actions.contains(&SharedUiAction::Plugins)
        {
            if let Ok(command) = actions_rx.try_recv()
                && let ControlCommand::SharedUiAction { action } = command
            {
                actions.push(action);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            actions.contains(&SharedUiAction::Plugins),
            "a slash command must take effect while the plugins load: {actions:?}"
        );
        assert!(
            worker_rx
                .as_mut()
                .ok_or("worker_rx present")?
                .try_recv()
                .is_err(),
            "no turn may run for a command"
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

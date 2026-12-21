//! The MCP connect gate: the prompts a loop holds until the connect batch
//! attaches, and the wait that gives up.

use super::*;

use std::time::Duration;

use crate::bus::{ControlCommand, NarrationEvent};
use crate::orchestrator::SourceChannels;
use crate::orchestrator::external::NoExternalTaskStore;
use crate::orchestrator::submit_gate::{MCP_CONNECT_GATE_TIMEOUT, SubmitGate};
use crate::tools::mcp::config::{McpAuthConfig, McpServerConfig, McpTransportType};
use crate::tools::mcp::runtime::{McpRuntime, failed_connect_batch};

/// A batch a connect that never produced one leaves: one server down.
fn failed_batch() -> McpRuntime {
    let server = McpServerConfig {
        name: "k8s".to_string(),
        transport: McpTransportType::Http,
        enabled: true,
        url: Some("http://localhost:7777/mcp".to_string()),
        headers: std::collections::HashMap::new(),
        auth: McpAuthConfig::None,
        command: None,
        cwd: None,
        args: Vec::new(),
        env: std::collections::HashMap::new(),
    };
    failed_connect_batch(&[server], "connect timed out")
}

/// WHEN a prompt is submitted while the connect batch is outstanding, THEN the
/// loop SHALL hold it, and SHALL dispatch it only once the batch reached the
/// worker as the attach.
#[tokio::test]
async fn mcp_connect_gate_holds_a_prompt_until_the_batch_lands() -> Result<()> {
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
    ctx_state.mcp_connect_gate = SubmitGate::pending();
    let (connect_tx, connect_rx) = mpsc::channel::<McpRuntime>(1);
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
            "a prompt submitted while the connect is in flight must dispatch no turn"
        );

        // -- Exec: the batch lands.
        connect_tx
            .send(failed_batch())
            .await
            .map_err(|_| "the batch should reach the loop")?;

        // -- Check: the attach reaches the worker, then the held prompt runs.
        match recv_worker_command(&mut worker_rx, "the connect batch").await? {
            WorkerCommand::AttachMcpConnectBatch(_) => {}
            _ => return Err("the landed batch must reach the worker as the attach".into()),
        }
        match recv_worker_command(&mut worker_rx, "the held prompt").await? {
            WorkerCommand::ExecuteTurn { prompt, .. } => {
                assert_eq!(
                    prompt, "hello",
                    "the prompt the gate held must run as submitted"
                );
            }
            _ => return Err("the held prompt must dispatch once the batch landed".into()),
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
        mcp_connect_rx: Some(connect_rx),
        plugin_load_rx: None,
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

/// WHEN a peer task arrives before the connect batch lands, THEN the loop SHALL
/// hold its turn, and SHALL dispatch it only once the batch reached the worker:
/// the turn reads a registry that carries the servers' tools.
#[tokio::test]
async fn mcp_connect_gate_holds_a_peer_task_until_the_batch_lands() -> Result<()> {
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
    ctx_state.mcp_connect_gate = SubmitGate::pending();
    let (connect_tx, connect_rx) = mpsc::channel::<McpRuntime>(1);
    // The router's own publish: the arrival is admitted to the loop's queue.
    bus.control()
        .publish(ControlCommand::EnqueueExternalPrompt {
            task_id: "task-a".to_string(),
            prompt: "prompt a".to_string(),
        })
        .map_err(|_| "the control channel should be open")?;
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
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(
            worker_rx
                .as_mut()
                .ok_or("worker_rx present")?
                .try_recv()
                .is_err(),
            "a peer task that arrives while the connect is in flight must run no turn"
        );

        // -- Exec: the batch lands.
        connect_tx
            .send(failed_batch())
            .await
            .map_err(|_| "the batch should reach the loop")?;

        // -- Check: the attach precedes the turn, and the turn carries the
        // task's own attribution.
        match recv_worker_command(&mut worker_rx, "the connect batch").await? {
            WorkerCommand::AttachMcpConnectBatch(_) => {}
            _ => return Err("the landed batch must reach the worker as the attach".into()),
        }
        match recv_worker_command(&mut worker_rx, "the held peer task").await? {
            WorkerCommand::ExecuteTurn {
                prompt, task_id, ..
            } => {
                assert_eq!(prompt, "prompt a", "the peer task must run its own prompt");
                assert_eq!(
                    task_id.as_deref(),
                    Some("task-a"),
                    "the held turn must keep the task it is attributed to"
                );
            }
            _ => return Err("the held peer task must dispatch once the batch landed".into()),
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
        mcp_connect_rx: Some(connect_rx),
        plugin_load_rx: None,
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

/// IF the connect ends without a batch, THEN the gate SHALL open and the prompts
/// it held SHALL run: nothing is left to wait for.
#[tokio::test]
async fn mcp_connect_gate_opens_when_the_connect_ends_without_a_batch() -> Result<()> {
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
    ctx_state.mcp_connect_gate = SubmitGate::pending();
    let (connect_tx, connect_rx) = mpsc::channel::<McpRuntime>(1);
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
            "the prompt must wait while the connect is in flight"
        );

        // -- Exec: the connect closes its hand without a batch.
        drop(connect_tx);

        // -- Check: the prompt the gate held runs.
        match recv_worker_command(&mut worker_rx, "the released prompt").await? {
            WorkerCommand::ExecuteTurn { prompt, .. } => {
                assert_eq!(
                    prompt, "hello",
                    "the held prompt must run once the connect ended"
                );
            }
            _ => return Err("the held prompt must dispatch once the connect ended".into()),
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
        mcp_connect_rx: Some(connect_rx),
        plugin_load_rx: None,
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

/// WHEN the connect wedges past the gate timeout, THEN the loop SHALL say so and
/// SHALL run the prompt it held: the input is never held for a batch that has
/// not landed.
#[tokio::test(start_paused = true)]
async fn mcp_connect_gate_releases_a_wedged_connect_at_the_timeout() -> Result<()> {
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
    ctx_state.mcp_connect_gate = SubmitGate::pending();
    // The batch never lands: the test keeps the sender alive and sends nothing.
    let (_connect_tx, connect_rx) = mpsc::channel::<McpRuntime>(1);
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
            "the prompt must wait for the batch before the gate gives up"
        );

        // -- Exec: the wait passes the gate's deadline.
        tokio::time::advance(MCP_CONNECT_GATE_TIMEOUT + Duration::from_millis(1)).await;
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
            warnings
                .iter()
                .any(|text| text.contains("MCP servers are still connecting")),
            "the gate must say the servers are still connecting: {warnings:?}"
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
        mcp_connect_rx: Some(connect_rx),
        plugin_load_rx: None,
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

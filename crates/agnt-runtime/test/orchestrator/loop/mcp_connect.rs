use agnt_kernel::CompactionSource;

use super::*;

use crate::orchestrator::SourceChannels;
use crate::orchestrator::external::NoExternalTaskStore;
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

/// WHEN the background connect leaves a batch, THEN the loop SHALL hand it to
/// the worker as the attach command, and SHALL keep running once the connect
/// closes its hand.
#[tokio::test]
async fn mcp_connect_batch_reaches_the_worker_as_an_attach() -> Result<()> {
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
    let (connect_tx, connect_rx) = mpsc::channel::<McpRuntime>(1);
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

    // -- Exec: the connect lands its batch.
    connect_tx
        .send(failed_batch())
        .await
        .map_err(|_| "the batch should reach the loop")?;

    let driver = async {
        match recv_worker_command(&mut worker_rx, "the connect batch").await? {
            WorkerCommand::AttachMcpConnectBatch(batch) => {
                assert!(
                    !batch.has_sessions(),
                    "the failed batch brings up no server"
                );
            }
            _ => return Err("the connect batch must reach the worker as an attach".into()),
        }
        // The connect closes its hand once it has left the batch. The loop must
        // read that as the ordinary end, not as a reason to stop: the sweep
        // requested after it is the proof it is still turning.
        drop(connect_tx);
        bus.control()
            .publish(crate::bus::ControlCommand::CompactionRequested {
                source: CompactionSource::Auto,
            })
            .map_err(|_| "the control channel should be open")?;
        match recv_worker_command(&mut worker_rx, "the sweep after the close").await? {
            WorkerCommand::RunCompaction { source } => {
                assert_eq!(
                    source,
                    CompactionSource::Auto,
                    "the loop must still dispatch after the connect closed"
                );
            }
            _ => return Err("the sweep must dispatch after the connect closed".into()),
        }
        // No cancel source is configured, so the closed event channel is the
        // loop's exit.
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

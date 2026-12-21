//! The A2A record row a dispatched completion draws.
//!
//! A completion notification is the prompt of a real conversation turn, and the
//! loop is its accepting boundary: no router sees it. The row the surface draws
//! for that turn is the kernel's A2A record — the data, never a rendering —
//! published here, once per dispatched completion.

use super::*;

use agnt_kernel::bus::Subscription;
use agnt_kernel::{A2aTaskRecord, SessionRecord};

use crate::orchestrator::SourceChannels;
use crate::orchestrator::external::{
    CompletionPrompt, ExternalArtifact, ExternalCompletion, ExternalPart, ExternalTaskRecord,
    ExternalTaskState, ExternalTaskStatus, NoExternalTaskStore,
};

/// The remote task the rich fixture reports.
const FIRST_ID: &str = "task-7";
/// The remote task the second fixture reports.
const SECOND_ID: &str = "task-8";

#[tokio::test]
async fn test_orchestrator_loop_completions_row_a_dispatched_completion_publishes_one_task_record()
-> Result<()> {
    // -- Setup & Fixtures
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_rx,
        worker_result_tx: _,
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
    } = h;
    // Subscribed before the loop starts, so the row reaches this hand.
    let mut stream_rx = bus.stream().subscribe();
    let (completion_tx, completion_rx) = mpsc::channel::<ExternalCompletion>(16);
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
    let sources = SourceChannels::<NoExternalTaskStore> {
        worker_result_rx: &mut worker_result_rx,
        blocking_response_rx: &mut blocking_response_rx,
        concurrent_response_rx: &mut concurrent_response_rx,
        control_rx: &mut control_rx,
        lifecycle_rx: &mut lifecycle_rx,
        task_cancel_rx: task_cancel_rx.take(),
        external_task_rx: None,
        external_completion_rx: Some(completion_rx),
        mcp_connect_rx: None,
        plugin_load_rx: None,
        external_task_store: None,
    };

    // -- Exec: an idle loop dispatches the arrival on the spot.
    let completion = rich_completion();
    let expected = completion.record()?;
    let dispatched_as = expected.clone();
    let driver = async {
        completion_tx
            .send(completion)
            .await
            .map_err(|_| "completion send failed")?;
        match recv_worker_command(&mut worker_rx, "the completion turn").await? {
            WorkerCommand::ExecuteTurn {
                prompt,
                task_id,
                payload,
                ..
            } => {
                // The turn input is the completion's own prompt derivation, never a
                // stored rendering and never the record's text.
                assert_eq!(
                    prompt,
                    dispatched_as.prompt_text(),
                    "the turn input is the completion's prompt derivation"
                );
                let payload = payload.ok_or("a completion turn carries the serialized record")?;
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&payload)?,
                    serde_json::to_value(&dispatched_as)?,
                    "the per-turn payload is the carried record, serialized once"
                );
                assert_eq!(task_id, None, "a completion turn stays unattributed");
            }
            _ => return Err("expected ExecuteTurn".into()),
        }
        drop(event_tx);
        Ok::<_, Box<dyn std::error::Error>>(())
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
    driven?;
    result.map_err(|e| format!("the orchestrator loop should end cleanly: {e}"))?;

    // -- Check: the dispatched turn drew exactly one record row, carrying the
    // completion's own record and no prompt row of rendered text.
    let records = stream_records(&mut stream_rx);
    assert_eq!(
        task_rows(&records),
        vec![&expected],
        "a dispatched completion draws exactly one record row, got {records:?}"
    );
    assert!(
        !records
            .iter()
            .any(|record| matches!(record, SessionRecord::Prompt(_))),
        "a completion draws no prompt row, got {records:?}"
    );
    Ok(())
}

/// WHEN the carried task omits every optional field, THE per-turn payload SHALL
/// carry that absence: the record keeps the keys, no field is invented.
#[tokio::test]
async fn test_orchestrator_loop_completions_row_payload_keeps_absent_fields_absent() -> Result<()> {
    // -- Setup & Fixtures
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_rx,
        worker_result_tx: _,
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
    } = h;
    let mut stream_rx = bus.stream().subscribe();
    let (completion_tx, completion_rx) = mpsc::channel::<ExternalCompletion>(16);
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
    let sources = SourceChannels::<NoExternalTaskStore> {
        worker_result_rx: &mut worker_result_rx,
        blocking_response_rx: &mut blocking_response_rx,
        concurrent_response_rx: &mut concurrent_response_rx,
        control_rx: &mut control_rx,
        lifecycle_rx: &mut lifecycle_rx,
        task_cancel_rx: task_cancel_rx.take(),
        external_task_rx: None,
        external_completion_rx: Some(completion_rx),
        mcp_connect_rx: None,
        plugin_load_rx: None,
        external_task_store: None,
    };

    // -- Exec
    let completion = external_completion(FIRST_ID);
    let expected = completion.record()?;
    let driver = async {
        completion_tx
            .send(completion)
            .await
            .map_err(|_| "completion send failed")?;
        if let WorkerCommand::ExecuteTurn { payload, .. } =
            recv_worker_command(&mut worker_rx, "the completion turn").await?
        {
            let payload = payload.ok_or("a completion turn carries the serialized record")?;
            let record: serde_json::Value = serde_json::from_str(&payload)?;
            let task = &record["task"];
            assert_eq!(record["agent_label"], "peer", "the peer label travels");
            assert!(
                task["contextId"].is_null(),
                "an absent context id serializes as null, got {record}"
            );
            assert!(
                task["parentTaskId"].is_null(),
                "an absent parent task id serializes as null, got {record}"
            );
            assert_eq!(
                task["artifacts"],
                serde_json::json!([]),
                "an empty artifact list stays a list, got {record}"
            );
            assert!(
                task["created_at"].is_null(),
                "an absent creation instant serializes as null, got {record}"
            );
            assert!(
                task["metadata"].is_null(),
                "absent metadata serializes as null, got {record}"
            );
        }
        drop(event_tx);
        Ok::<_, Box<dyn std::error::Error>>(())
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
    driven?;
    result.map_err(|e| format!("the orchestrator loop should end cleanly: {e}"))?;

    // -- Check: the row carries the same record, with nothing invented either.
    let records = stream_records(&mut stream_rx);
    assert_eq!(
        task_rows(&records),
        vec![&expected],
        "the row carries the record the payload serialized"
    );
    Ok(())
}

#[tokio::test]
async fn test_orchestrator_loop_completions_row_one_row_per_dispatched_completion_in_buffer_order()
-> Result<()> {
    // -- Setup & Fixtures
    let h = Harness::new();
    let Harness {
        event_tx,
        event_rx,
        worker_tx,
        mut worker_rx,
        worker_result_tx,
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
    } = h;
    let mut stream_rx = bus.stream().subscribe();
    let (completion_tx, completion_rx) = mpsc::channel::<ExternalCompletion>(16);
    let mut slash = SlashStage;
    let mut permission = MockPermission::new();
    let mut ui_request = MockUiRequest::new();
    let mut session = MockSession::new();
    // A busy worker buffers both arrivals before either turn runs.
    ctx_state.worker_active = true;
    let mut ctx = make_ctx(
        &worker_tx,
        &blocking_tx,
        &concurrent_tx,
        &bus,
        &mut ctx_state,
    );
    let sources = SourceChannels::<NoExternalTaskStore> {
        worker_result_rx: &mut worker_result_rx,
        blocking_response_rx: &mut blocking_response_rx,
        concurrent_response_rx: &mut concurrent_response_rx,
        control_rx: &mut control_rx,
        lifecycle_rx: &mut lifecycle_rx,
        task_cancel_rx: task_cancel_rx.take(),
        external_task_rx: None,
        external_completion_rx: Some(completion_rx),
        mcp_connect_rx: None,
        plugin_load_rx: None,
        external_task_store: None,
    };

    // -- Exec: one turn per idle cycle, in the order the completions arrived.
    let driver = async {
        completion_tx
            .send(external_completion(FIRST_ID))
            .await
            .map_err(|_| "first completion send failed")?;
        completion_tx
            .send(external_completion(SECOND_ID))
            .await
            .map_err(|_| "second completion send failed")?;
        // Both arrivals are buffered while the worker is busy.
        worker_result_tx
            .send(turn_completed())
            .await
            .map_err(|_| "worker result send failed")?;
        let first = recv_prompt(&mut worker_rx, "the first buffered completion").await?;
        worker_result_tx
            .send(turn_completed())
            .await
            .map_err(|_| "worker result send failed")?;
        let second = recv_prompt(&mut worker_rx, "the second buffered completion").await?;
        drop(event_tx);
        Ok::<_, Box<dyn std::error::Error>>((first, second))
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
    let (first, second) = driven?;
    result.map_err(|e| format!("the orchestrator loop should end cleanly: {e}"))?;

    // -- Check: each turn carries its own record's line, and each draws its own
    // row, in buffer order.
    assert_eq!(first, completion_line(FIRST_ID));
    assert_eq!(second, completion_line(SECOND_ID));
    let records = stream_records(&mut stream_rx);
    let ids: Vec<&str> = task_rows(&records)
        .into_iter()
        .map(|record| record.task.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec![FIRST_ID, SECOND_ID],
        "each dispatched completion draws its own row, in buffer order"
    );
    Ok(())
}

// region:    --- Support

/// A completion whose carried record uses every field a dispatch must keep.
fn rich_completion() -> ExternalCompletion {
    ExternalCompletion {
        task_id: FIRST_ID.to_string(),
        agent_label: "peer-agent".to_string(),
        task: ExternalTaskRecord {
            id: FIRST_ID.to_string(),
            context_id: Some("ctx-42".to_string()),
            parent_task_id: Some("parent-1".to_string()),
            status: ExternalTaskStatus {
                state: ExternalTaskState::Completed,
                timestamp: chrono::Utc::now(),
                message: None,
            },
            history: None,
            artifacts: vec![ExternalArtifact {
                artifact_id: "artifact-1".to_string(),
                name: Some("result".to_string()),
                parts: vec![ExternalPart::Text {
                    text: "the answer".to_string(),
                }],
                metadata: None,
            }],
            created_at: None,
            metadata: None,
        },
    }
}

/// Every record published on the stream, in publication order.
fn stream_records(stream_rx: &mut Subscription<SessionRecord>) -> Vec<SessionRecord> {
    std::iter::from_fn(|| stream_rx.try_recv().ok()).collect()
}

/// The A2A record rows of `records`, in publication order.
fn task_rows(records: &[SessionRecord]) -> Vec<&A2aTaskRecord> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::A2aTask(record) => Some(record),
            _ => None,
        })
        .collect()
}

/// The prompt of the next turn the loop starts.
async fn recv_prompt(
    worker_rx: &mut Option<mpsc::Receiver<WorkerCommand>>,
    what: &str,
) -> Result<String> {
    match recv_worker_command(worker_rx, what).await? {
        WorkerCommand::ExecuteTurn { prompt, .. } => Ok(prompt),
        _ => Err(format!("{what}: expected ExecuteTurn").into()),
    }
}

/// The result the worker sends when a turn finishes without a stop.
fn turn_completed() -> TurnResult {
    TurnResult::from_end(TurnEnd::Completed {
        value: Value::nothing(Span::test_data()),
    })
}

// endregion: --- Support

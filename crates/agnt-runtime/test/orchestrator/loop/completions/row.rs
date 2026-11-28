//! The prompt row a dispatched completion draws.
//!
//! A completion notification is the prompt of a real conversation turn, and the
//! loop is its accepting boundary: no router sees it. The row the surface draws
//! for that turn is therefore published here, once per dispatched completion.

use super::*;

use agnt_kernel::PromptRecord;
use agnt_kernel::SessionRecord;
use agnt_kernel::bus::Subscription;

use crate::orchestrator::SourceChannels;
use crate::orchestrator::external::{
    ExternalArtifact, ExternalCompletion, ExternalPart, ExternalTaskRecord, ExternalTaskState,
    ExternalTaskStatus, NoExternalTaskStore,
};

const FIRST_PROMPT: &str =
    "[A2A] Task 7f3a1c by peer-agent: completed. Call tasks_get for details.";
const SECOND_PROMPT: &str = "[A2A] Task 9b2d44 by peer-agent: failed. Call tasks_get for details.";

#[tokio::test]
async fn test_orchestrator_loop_completions_row_a_dispatched_completion_publishes_one_user_row_record()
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
        external_task_store: None,
    };

    // -- Exec: an idle loop dispatches the arrival on the spot.
    let completion = rich_completion();
    let driver = async {
        completion_tx
            .send(completion)
            .await
            .map_err(|_| "completion send failed")?;
        match recv_worker_command(&mut worker_rx, "the completion turn").await? {
            WorkerCommand::ExecuteTurn {
                prompt, task_id, ..
            } => {
                // The turn input is today's rendering, then the carried record.
                let (prose, record) = split_completion_prompt(&prompt)?;
                assert_eq!(
                    prose, FIRST_PROMPT,
                    "the prose line the caller rendered starts the turn input"
                );
                assert_eq!(record["id"], "task-7", "the carried task id travels");
                assert_eq!(
                    record["contextId"], "ctx-42",
                    "the carried context id travels"
                );
                assert_eq!(
                    record["parentTaskId"], "parent-1",
                    "the carried parent task id travels"
                );
                assert_eq!(
                    record["status"]["state"], "TASK_STATE_COMPLETED",
                    "the carried state travels in the wire's spelling"
                );
                assert_eq!(
                    record["artifacts"][0]["artifactId"], "artifact-1",
                    "the result payload travels"
                );
                assert_eq!(
                    record["artifacts"][0]["parts"][0]["text"], "the answer",
                    "the artifact content travels"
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

    // -- Check: the dispatched turn drew exactly one user row, carrying the
    // completion's own text and no attribution.
    let prompts = prompt_rows(&mut stream_rx);
    assert_eq!(
        prompts.len(),
        1,
        "a dispatched completion draws exactly one row, got {prompts:?}"
    );
    assert_eq!(prompts[0].text, FIRST_PROMPT);
    assert!(
        prompts[0].task_id.is_none(),
        "a completion turn belongs to no local attribution, got {:?}",
        prompts[0].task_id
    );
    Ok(())
}

#[tokio::test]
async fn test_orchestrator_loop_completions_row_record_carries_no_identity_stamps() -> Result<()> {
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
        external_task_store: None,
    };

    // -- Exec
    let before = chrono::Utc::now().timestamp_millis();
    let driver = async {
        completion_tx
            .send(external_completion("task-7", FIRST_PROMPT))
            .await
            .map_err(|_| "completion send failed")?;
        if let WorkerCommand::ExecuteTurn { prompt, .. } =
            recv_worker_command(&mut worker_rx, "the completion turn").await?
        {
            // Absence is carried as absence: the block still holds every field.
            let (_, record) = split_completion_prompt(&prompt)?;
            assert_eq!(record["id"], "task-7");
            assert!(
                record["contextId"].is_null(),
                "an absent context id serializes as null, got {record}"
            );
            assert!(
                record["parentTaskId"].is_null(),
                "an absent parent task id serializes as null, got {record}"
            );
            assert_eq!(
                record["artifacts"],
                serde_json::json!([]),
                "an empty artifact list stays a list, got {record}"
            );
            assert!(
                record["created_at"].is_null(),
                "an absent creation instant serializes as null, got {record}"
            );
            assert!(
                record["metadata"].is_null(),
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
    let after = chrono::Utc::now().timestamp_millis();

    // -- Check: the loop knows when it dispatched the turn and nothing about
    // the model or the persona, so the row records the instant and no identity.
    let prompts = prompt_rows(&mut stream_rx);
    let prompt = prompts
        .first()
        .ok_or("a dispatched completion should draw a row")?;
    let millis = prompt
        .stamps
        .millis
        .ok_or("the dispatching loop should stamp the instant")?;
    assert!(
        (before..=after).contains(&millis),
        "the stamp should be the dispatch instant, got {millis} outside {before}..={after}"
    );
    assert!(
        prompt.stamps.model.is_none(),
        "the loop reaches no model identity, got {:?}",
        prompt.stamps.model
    );
    assert!(
        prompt.stamps.agent.is_none(),
        "the loop reaches no persona identity, got {:?}",
        prompt.stamps.agent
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
        external_task_store: None,
    };

    // -- Exec: one turn per idle cycle, in the order the completions arrived.
    let driver = async {
        completion_tx
            .send(external_completion("task-7", FIRST_PROMPT))
            .await
            .map_err(|_| "first completion send failed")?;
        completion_tx
            .send(external_completion("task-8", SECOND_PROMPT))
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

    // -- Check
    let (first_prose, first_record) = split_completion_prompt(&first)?;
    let (second_prose, second_record) = split_completion_prompt(&second)?;
    assert_eq!(first_prose, FIRST_PROMPT);
    assert_eq!(second_prose, SECOND_PROMPT);
    assert_eq!(first_record["id"], "task-7");
    assert_eq!(second_record["id"], "task-8");
    let prompts = prompt_rows(&mut stream_rx);
    let texts: Vec<String> = prompts.into_iter().map(|prompt| prompt.text).collect();
    assert_eq!(
        texts,
        vec![FIRST_PROMPT.to_string(), SECOND_PROMPT.to_string()],
        "each dispatched completion draws its own row, in buffer order"
    );
    Ok(())
}

// region:    --- Support

/// A completion whose carried record uses every field a dispatch must keep.
fn rich_completion() -> ExternalCompletion {
    ExternalCompletion {
        task_id: "task-7".to_string(),
        prompt: FIRST_PROMPT.to_string(),
        agent_label: "peer-agent".to_string(),
        task: ExternalTaskRecord {
            id: "task-7".to_string(),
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

/// The prompt rows published on the stream, in publication order.
fn prompt_rows(stream_rx: &mut Subscription<SessionRecord>) -> Vec<PromptRecord> {
    std::iter::from_fn(|| stream_rx.try_recv().ok())
        .filter_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt),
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

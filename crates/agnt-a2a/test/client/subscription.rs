//! The identifier binding a subscription's stream assembly enforces.
//!
//! The stream names the task it reports on in every event, and the returned
//! task is assembled from those events. An event that names another task,
//! another context, or an identifier the record already binds to something else
//! would splice a foreign record into the task, so it is refused.

use serde_json::{Value, json};

use super::SubscriptionRecord;
use crate::{A2aError, IdentityKind, TaskState};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The task the subscription asked for.
const TASK_ID: &str = "task-a";
/// The context every bound event reports.
const CONTEXT_ID: &str = "ctx-1";
/// The wire's RFC 3339 instant, milliseconds and a fixed `Z`.
const TIMESTAMP: &str = "2023-11-14T22:13:20.000Z";

// ---------------------------------------------------------------------------
// The task id
// ---------------------------------------------------------------------------

/// WHEN a task event names another task, THEN the assembly SHALL refuse it,
/// naming both ids.
#[test]
fn test_client_subscription_task_event_naming_another_task_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);
    let event = json!({"task": task_json("task-b", Some(CONTEXT_ID), "TASK_STATE_WORKING")});

    // -- Exec
    let refusal = record
        .absorb(&event)
        .err()
        .ok_or("a foreign task id must be refused")?;

    // -- Check
    assert_eq!(
        refusal,
        A2aError::IdentityMismatch {
            kind: IdentityKind::Task,
            task_id: TASK_ID.to_string(),
            actual: "task-b".to_string(),
        }
    );
    Ok(())
}

/// WHEN a status update names another task, THEN the assembly SHALL refuse it,
/// naming both ids.
#[test]
fn test_client_subscription_status_update_naming_another_task_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);
    let event = json!({
        "statusUpdate": {
            "taskId": "task-b",
            "status": {"state": "TASK_STATE_COMPLETED", "timestamp": TIMESTAMP}
        }
    });

    // -- Exec
    let refusal = record
        .absorb(&event)
        .err()
        .ok_or("a foreign task id must be refused")?;

    // -- Check
    assert_eq!(
        refusal,
        A2aError::IdentityMismatch {
            kind: IdentityKind::Task,
            task_id: TASK_ID.to_string(),
            actual: "task-b".to_string(),
        }
    );
    Ok(())
}

/// WHEN an artifact update names another task, THEN the assembly SHALL refuse
/// it, naming both ids.
#[test]
fn test_client_subscription_artifact_update_naming_another_task_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);
    let event = json!({
        "artifactUpdate": {
            "taskId": "task-b",
            "artifact": {"artifactId": "artifact-1", "parts": [{"text": "partial"}]}
        }
    });

    // -- Exec
    let refusal = record
        .absorb(&event)
        .err()
        .ok_or("a foreign task id must be refused")?;

    // -- Check
    assert_eq!(
        refusal,
        A2aError::IdentityMismatch {
            kind: IdentityKind::Task,
            task_id: TASK_ID.to_string(),
            actual: "task-b".to_string(),
        }
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The context id
// ---------------------------------------------------------------------------

/// WHEN the stream reports a second context id for the same task, THEN the
/// assembly SHALL refuse it: one record cannot change session mid-stream.
#[test]
fn test_client_subscription_second_context_id_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);
    record.absorb(&json!({
        "task": task_json(TASK_ID, Some(CONTEXT_ID), "TASK_STATE_WORKING")
    }))?;
    let event = json!({
        "statusUpdate": {
            "taskId": TASK_ID,
            "contextId": "ctx-2",
            "status": {"state": "TASK_STATE_WORKING", "timestamp": TIMESTAMP}
        }
    });

    // -- Exec
    let refusal = record
        .absorb(&event)
        .err()
        .ok_or("a second context id must be refused")?;

    // -- Check
    assert_eq!(
        refusal,
        A2aError::IdentityMismatch {
            kind: IdentityKind::Context,
            task_id: TASK_ID.to_string(),
            actual: "ctx-2".to_string(),
        }
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The message id
// ---------------------------------------------------------------------------

/// WHEN a terminal status message carries an id that names the task, THEN the
/// assembly SHALL refuse it and SHALL NOT return the task: an id belongs to one
/// record, and a message id that names a task is a spliced record.
#[test]
fn test_client_subscription_terminal_message_naming_the_task_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);
    let event = terminal_update(TASK_ID, TASK_ID);

    // -- Exec
    let refusal = record
        .absorb(&event)
        .err()
        .ok_or("a message id naming the task must be refused")?;

    // -- Check
    assert_eq!(
        refusal,
        A2aError::IdentityMismatch {
            kind: IdentityKind::Message,
            task_id: TASK_ID.to_string(),
            actual: TASK_ID.to_string(),
        }
    );
    Ok(())
}

/// WHEN a status message carries an id that names the context, THEN the
/// assembly SHALL refuse it.
#[test]
fn test_client_subscription_message_naming_the_context_is_refused() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);
    record.absorb(&json!({
        "task": task_json(TASK_ID, Some(CONTEXT_ID), "TASK_STATE_WORKING")
    }))?;
    let event = terminal_update(TASK_ID, CONTEXT_ID);

    // -- Exec
    let refusal = record
        .absorb(&event)
        .err()
        .ok_or("a message id naming the context must be refused")?;

    // -- Check
    assert_eq!(
        refusal,
        A2aError::IdentityMismatch {
            kind: IdentityKind::Message,
            task_id: TASK_ID.to_string(),
            actual: CONTEXT_ID.to_string(),
        }
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// A bound stream
// ---------------------------------------------------------------------------

/// WHILE every identifier binds, THE assembly SHALL return the subscribed task
/// with the context and artifacts the stream reported.
#[test]
fn test_client_subscription_bound_stream_returns_the_subscribed_task() -> Result<()> {
    // -- Setup & Fixtures
    let mut record = SubscriptionRecord::new(TASK_ID);

    // -- Exec
    let started = record.absorb(&json!({
        "task": task_json(TASK_ID, Some(CONTEXT_ID), "TASK_STATE_WORKING")
    }))?;
    record.absorb(&json!({
        "artifactUpdate": {
            "taskId": TASK_ID,
            "artifact": {"artifactId": "artifact-1", "parts": [{"text": "partial"}]}
        }
    }))?;
    let finished = record.absorb(&terminal_update(TASK_ID, "msg-1"))?;

    // -- Check
    assert!(
        started.is_none(),
        "a working task event continues the stream"
    );
    let task = finished.ok_or("a terminal status update returns the task")?;
    assert_eq!(task.id, TASK_ID, "the returned task is the subscribed task");
    assert_eq!(task.context_id.as_deref(), Some(CONTEXT_ID));
    assert_eq!(task.status.state, TaskState::Completed);
    assert_eq!(
        task.artifacts
            .iter()
            .map(|artifact| artifact.artifact_id.as_str())
            .collect::<Vec<_>>(),
        vec!["artifact-1"],
        "the artifacts the stream reported travel with the task"
    );
    Ok(())
}

// region:    --- Test Support

/// A terminal status update for `task_id` whose status message carries
/// `message_id`.
fn terminal_update(task_id: &str, message_id: &str) -> Value {
    json!({
        "statusUpdate": {
            "taskId": task_id,
            "status": {
                "state": "TASK_STATE_COMPLETED",
                "timestamp": TIMESTAMP,
                "message": {
                    "role": "ROLE_AGENT",
                    "parts": [{"text": "done"}],
                    "messageId": message_id
                }
            }
        }
    })
}

/// A task event body named `id` in `state`, in the context `context_id`.
fn task_json(id: &str, context_id: Option<&str>, state: &str) -> Value {
    let mut task = json!({
        "id": id,
        "status": {"state": state, "timestamp": TIMESTAMP},
        "artifacts": []
    });
    if let Some(context_id) = context_id {
        task["contextId"] = json!(context_id);
    }
    task
}

// endregion: --- Test Support

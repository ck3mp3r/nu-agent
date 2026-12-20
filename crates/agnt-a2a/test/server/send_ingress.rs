//! The non-stream send intake refuses a message it cannot deserialize, and
//! answers a task record it cannot serialize as a server fault.
//!
//! The handler used to synthesize a message with no parts when the incoming one
//! did not deserialize, then append it to the task's history: an unattributed
//! record in the transcript. It refuses the request instead, naming the task id
//! it created, and writes nothing.
//!
//! The same handler answered 200 with a `null` task when the record it returned
//! failed to serialize. It answers 500 naming the task id instead.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::Json;
use axum::body::to_bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Serialize, Serializer};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::{handle_tasks_send, task_response};
use crate::server::Readiness;
use crate::{AgentCard, AppState, InMemoryTaskStore, IncomingTask, PeerCache};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the incoming message fails to deserialize, THEN the handler SHALL
/// respond HTTP 400 naming the task id and SHALL write no record into the task.
#[tokio::test]
async fn test_server_tasks_send_malformed_message_http_400() -> Result<()> {
    // -- Setup & Fixtures
    let (state, mut incoming_rx) = test_state();
    // A message the request shape accepts (`role` and `parts` are present) whose
    // body the crate's own `Message` type cannot read: `messageId` is a number.
    let body = json!({
        "message": {
            "role": "ROLE_USER",
            "parts": [{"type": "text", "text": "hi"}],
            "messageId": 42
        }
    });

    // -- Exec
    let response = handle_tasks_send(State(state.clone()), axum::Json(body))
        .await
        .into_response();

    // -- Check
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "an unparseable message is a client error, not a minted one"
    );
    let bytes = to_bytes(response.into_body(), usize::MAX).await?;
    let body: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(body["error"]["code"], 400);
    assert_eq!(body["error"]["status"], "BAD_REQUEST");
    assert_eq!(body["error"]["details"][0]["reason"], "INVALID_ARGUMENT");
    let task_id = body["error"]["details"][0]["metadata"]["taskId"]
        .as_str()
        .ok_or("the refusal names the task id")?;

    let task = state
        .task_store
        .get_task(task_id)
        .map_err(|e| format!("the created task should be readable: {e}"))?;
    assert!(
        task.history.is_none(),
        "no synthesized message may reach the task history"
    );
    assert!(
        incoming_rx.try_recv().is_err(),
        "no synthesized record may be published to the loop"
    );
    Ok(())
}

/// WHEN the task record fails to serialize, THEN the response SHALL be HTTP 500
/// naming the task id and SHALL NOT carry a success envelope with a null task.
#[test]
fn test_server_tasks_send_unserializable_task_http_500() -> Result<()> {
    // -- Setup & Fixtures
    let task_id = "task-1";

    // -- Exec
    let (status, (_, Json(body))) = task_response(&Unserializable, task_id);

    // -- Check
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "a record that cannot be serialized is a server fault"
    );
    assert_eq!(body["error"]["code"], 500);
    assert_eq!(body["error"]["status"], "INTERNAL_ERROR");
    assert_eq!(body["error"]["details"][0]["reason"], "INTERNAL_ERROR");
    assert_eq!(body["error"]["details"][0]["metadata"]["taskId"], task_id);
    assert!(
        body.get("task").is_none(),
        "a success envelope would carry a null task"
    );
    Ok(())
}

/// WHEN the task record serializes, THEN the response SHALL be HTTP 200 with the
/// task payload in the success envelope.
#[test]
fn test_server_tasks_send_serializable_task_http_200() -> Result<()> {
    // -- Setup & Fixtures
    let task = InMemoryTaskStore::default().create_task(None, None, None);

    // -- Exec
    let (status, (_, Json(body))) = task_response(&task, &task.id);

    // -- Check
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["task"]["id"], task.id.as_str());
    Ok(())
}

// region:    --- Test Support

/// A record whose serialization always fails.
struct Unserializable;

impl Serialize for Unserializable {
    fn serialize<S: Serializer>(&self, _serializer: S) -> core::result::Result<S::Ok, S::Error> {
        Err(<S::Error as serde::ser::Error>::custom(
            "injected serialization failure",
        ))
    }
}

/// A handler state with nothing wired to a peer, plus the hand on the incoming
/// task queue the refusal must leave empty.
fn test_state() -> (AppState, mpsc::Receiver<IncomingTask>) {
    let (incoming_tasks_tx, incoming_tasks_rx) = mpsc::channel::<IncomingTask>(4);
    let (task_cancel_tx, _task_cancel_rx) = mpsc::unbounded_channel::<String>();
    let state = AppState {
        task_store: Arc::new(InMemoryTaskStore::default()),
        agent_card: Arc::new(RwLock::new(AgentCard::default())),
        incoming_tasks_tx,
        task_cancel_tx,
        peer_cache: Arc::new(PeerCache::default()),
        files: Arc::new(RwLock::new(HashMap::new())),
        blocking_timeout: Duration::from_millis(50),
        readiness: Readiness::default(),
    };
    (state, incoming_tasks_rx)
}

// endregion: --- Test Support

//! The send-stream intake refuses a message it cannot deserialize.
//!
//! The handler used to synthesize a message with no parts when the incoming one
//! did not deserialize, then append it to the task's history: an unattributed
//! record in the transcript. It refuses the request instead, naming the task id
//! it created, and writes nothing.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::body::to_bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::handle_tasks_send_stream;
use crate::server::Readiness;
use crate::{AgentCard, AppState, InMemoryTaskStore, IncomingTask, PeerCache};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the incoming message fails to deserialize, THEN the handler SHALL
/// respond HTTP 400 naming the task id and SHALL write no record into the task.
#[tokio::test]
async fn test_server_send_stream_unparseable_message_returns_400_with_task_id() -> Result<()> {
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
    let refused = handle_tasks_send_stream(State(state.clone()), axum::Json(body)).await;
    let Err(refusal) = refused else {
        return Err("an unparseable message must be refused, not streamed".into());
    };
    let response = refusal.into_response();

    // -- Check
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "an unparseable message is a client error"
    );
    let bytes = to_bytes(response.into_body(), usize::MAX).await?;
    let body: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(body["error"]["code"], 400);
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

/// WHEN the incoming message carries an empty `parts` array, THEN the handler
/// SHALL respond HTTP 400 naming the task id and SHALL write no record into the
/// task.
#[tokio::test]
async fn test_server_send_stream_empty_parts_returns_400_with_task_id() -> Result<()> {
    // -- Setup & Fixtures
    let (state, mut incoming_rx) = test_state();
    // Every field the request shape checks is present and well typed; only the
    // part count is empty, which spec §2.2 and §5.7 forbid.
    let body = json!({
        "message": {
            "role": "ROLE_USER",
            "parts": [],
            "messageId": "msg-empty-parts"
        }
    });

    // -- Exec
    let refused = handle_tasks_send_stream(State(state.clone()), axum::Json(body)).await;
    let Err(refusal) = refused else {
        return Err("a message with no parts must be refused, not streamed".into());
    };
    let response = refusal.into_response();

    // -- Check
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "an empty parts array is a client error"
    );
    let bytes = to_bytes(response.into_body(), usize::MAX).await?;
    let body: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(body["error"]["code"], 400);
    assert_eq!(body["error"]["details"][0]["reason"], "INVALID_ARGUMENT");
    let message = body["error"]["message"]
        .as_str()
        .ok_or("the refusal explains itself")?;
    assert!(
        message.contains("parts"),
        "the refusal names the offending field: {message}"
    );
    let task_id = body["error"]["details"][0]["metadata"]["taskId"]
        .as_str()
        .ok_or("the refusal names the task id")?;

    let task = state
        .task_store
        .get_task(task_id)
        .map_err(|e| format!("the created task should be readable: {e}"))?;
    assert!(
        task.history.is_none(),
        "a message with no parts may not reach the task history"
    );
    assert!(
        incoming_rx.try_recv().is_err(),
        "a message with no parts may not be published to the loop"
    );
    Ok(())
}

// region:    --- Test Support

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

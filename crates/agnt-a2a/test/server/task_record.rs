//! The task record sites of the A2A server answer a record they cannot
//! serialize with a server fault naming the task, never a 200 success envelope
//! that carries a `null` record.

use axum::Json;
use axum::http::StatusCode;
use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use super::task_response;
use crate::InMemoryTaskStore;
use crate::server::response::serialize_record;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN `tasks/get` cannot serialize the task record, THEN the answer SHALL be
/// HTTP 500 naming the task id and SHALL NOT carry a success envelope.
#[test]
fn test_server_task_record_get_unserializable_http_500() -> Result<()> {
    // -- Setup & Fixtures
    let task_id = "task-get";

    // -- Exec
    let (status, (_, Json(body))) = task_response(&Unserializable, task_id);

    // -- Check
    assert_task_fault(status, &body, task_id)
}

/// WHEN `tasks/cancel` cannot serialize the task record, THEN the answer SHALL
/// be HTTP 500 naming the task id and SHALL NOT carry a success envelope.
#[test]
fn test_server_task_record_cancel_unserializable_http_500() -> Result<()> {
    // -- Setup & Fixtures
    let task_id = "task-cancel";

    // -- Exec
    let (status, (_, Json(body))) = task_response(&Unserializable, task_id);

    // -- Check
    assert_task_fault(status, &body, task_id)
}

/// WHEN `tasks/list` cannot serialize one row of the page, THEN the answer
/// SHALL be HTTP 500 naming that task id and SHALL NOT carry a task page.
#[test]
fn test_server_task_record_list_unserializable_http_500() -> Result<()> {
    // -- Setup & Fixtures
    let task_id = "task-list";

    // -- Exec
    let (status, (_, Json(body))) =
        match serialize_record(&Unserializable, json!({"taskId": task_id})) {
            Ok(value) => {
                return Err(format!(
                    "a record that cannot serialize must not yield a value: {value}"
                )
                .into());
            }
            Err(mapped) => *mapped,
        };

    // -- Check
    assert_task_fault(status, &body, task_id)
}

/// WHEN the task record serializes, THEN the answer SHALL be HTTP 200 with the
/// task payload in the success envelope.
#[test]
fn test_server_task_record_get_serializable_http_200() -> Result<()> {
    // -- Setup & Fixtures
    let task = InMemoryTaskStore::default().create_task(None, None, None);

    // -- Exec
    let (status, (_, Json(body))) = task_response(&task, &task.id);

    // -- Check
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["task"]["id"], task.id.as_str());
    Ok(())
}

/// WHEN a listed task record serializes, THEN the page row SHALL carry the
/// task payload.
#[test]
fn test_server_task_record_list_serializable_value() -> Result<()> {
    // -- Setup & Fixtures
    let task = InMemoryTaskStore::default().create_task(None, None, None);

    // -- Exec
    let value = serialize_record(&task, json!({"taskId": task.id}))
        .map_err(|_| "a plain task record should serialize")?;

    // -- Check
    assert_eq!(value["id"], task.id.as_str());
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

/// Assert the mapped answer for one task record that cannot be serialized.
fn assert_task_fault(status: StatusCode, body: &Value, task_id: &str) -> Result<()> {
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
    let message = body["error"]["message"]
        .as_str()
        .ok_or("the error body should carry a message")?;
    assert!(
        !message.contains("injected serialization failure"),
        "the serde fault text must not reach the client, got: {message}"
    );
    Ok(())
}

// endregion: --- Test Support

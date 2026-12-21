use axum::{Json, http::StatusCode, response::IntoResponse};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// A2A response helpers (spec §11.4, §11.6)
// ---------------------------------------------------------------------------

/// Wrap a task/result value in the A2A response format.
pub fn a2a_ok(task: Value) -> Value {
    json!({ "task": task })
}

/// Build an A2A error response body (spec §11.6).
///
/// `status` is the HTTP-ish status string; `reason` is the A2A error type in
/// UPPER_SNAKE_CASE without the "Error" suffix (spec §5.4, §11.6).
pub fn a2a_error(code: u16, status: &str, reason: &str, message: &str) -> Value {
    json!({
        "error": {
            "code": code,
            "status": status,
            "message": message,
            "details": [{
                "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                "reason": reason,
                "domain": "a2a-protocol.org",
            }],
        }
    })
}

/// Build an A2A error response with metadata.
pub fn a2a_error_with_meta(
    code: u16,
    status: &str,
    reason: &str,
    message: &str,
    metadata: Value,
) -> Value {
    json!({
        "error": {
            "code": code,
            "status": status,
            "message": message,
            "details": [{
                "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                "reason": reason,
                "domain": "a2a-protocol.org",
                "metadata": metadata,
            }],
        }
    })
}

pub fn a2a_json_response(body: Value) -> (axum::http::HeaderMap, Json<Value>) {
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        axum::http::header::CONTENT_TYPE,
        // Static constant; from_static is infallible for a valid value.
        axum::http::HeaderValue::from_static("application/a2a+json"),
    );
    (headers, Json(body))
}

/// An A2A JSON response: status, headers, and body.
pub(crate) type A2aResponse = (StatusCode, (axum::http::HeaderMap, Json<Value>));

/// Serialize one record for a response body.
///
/// A record is plain data, so serialization fails only in pathological cases.
/// The failure answers 500 naming the record: an answer that carried a `null`
/// record would read as a success with no payload. `metadata` names the record
/// in the error body; the serde fault text goes to the log, not the client.
///
/// The error is the answer itself, boxed so a handler's `Result` keeps a small
/// error.
pub(crate) fn serialize_record<T: serde::Serialize>(
    record: &T,
    metadata: Value,
) -> Result<Value, Box<A2aResponse>> {
    match serde_json::to_value(record) {
        Ok(value) => Ok(value),
        Err(e) => {
            log::warn!("a response record failed to serialize ({metadata}): {e}");
            let err = a2a_error_with_meta(
                500,
                "INTERNAL_ERROR",
                "INTERNAL_ERROR",
                "Failed to serialize the response record",
                metadata,
            );
            Err(Box::new((
                StatusCode::INTERNAL_SERVER_ERROR,
                a2a_json_response(err),
            )))
        }
    }
}

/// Answer with one record in an A2A envelope, or answer 500 naming the record.
///
/// `envelope` wraps the serialized record for the success body.
pub(crate) fn record_response<T: serde::Serialize>(
    record: &T,
    metadata: Value,
    envelope: impl FnOnce(Value) -> Value,
) -> A2aResponse {
    match serialize_record(record, metadata) {
        Ok(value) => (StatusCode::OK, a2a_json_response(envelope(value))),
        Err(response) => *response,
    }
}

/// The answer for one task record: the `task` envelope, or a 500 naming it.
pub(crate) fn task_response<T: serde::Serialize>(task: &T, task_id: &str) -> A2aResponse {
    record_response(task, json!({"taskId": task_id}), a2a_ok)
}

/// Small error wrapper for streaming handlers.
///
/// `axum::http::Response` is 128 bytes, which trips the `result_large_err`
/// lint when returned directly as a `Result` `Err`. Boxing it and implementing
/// `IntoResponse` keeps the error pointer-sized while satisfying both axum's
/// `Handler` bound and the lint.
#[derive(Debug)]
pub struct SseError(Box<axum::response::Response>);

impl SseError {
    pub fn new(response: axum::response::Response) -> Self {
        Self(Box::new(response))
    }
}

impl From<(axum::http::StatusCode, (axum::http::HeaderMap, Json<Value>))> for SseError {
    fn from(tuple: (axum::http::StatusCode, (axum::http::HeaderMap, Json<Value>))) -> Self {
        Self::new(tuple.into_response())
    }
}

impl axum::response::IntoResponse for SseError {
    fn into_response(self) -> axum::response::Response {
        *self.0
    }
}

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
};
use serde_json::{Value, json};

use crate::AgentCard;

use super::super::AppState;
use super::super::response::{record_response, serialize_record};

pub async fn handle_agent_card(State(state): State<AppState>) -> impl IntoResponse {
    // Clone the fields we need and drop the read guard before doing any
    // fallible work (serialization, header parsing) so concurrent writers are
    // not blocked while we assemble the response.
    let (card, version) = {
        let card = state.read_agent_card();
        ((*card).clone(), card.version.clone())
    };

    // Errors here can only arise from an invalid card value or invalid header
    // value; the card comes from in-process config, so treat a failure as a
    // 500 rather than panicking.
    let card_value = match serialize_record(&card, card_metadata(&card)) {
        Ok(v) => v,
        Err(response) => return (*response).into_response(),
    };
    match format!("\"{version}\"").parse::<HeaderValue>() {
        Ok(etag) => {
            let mut headers = HeaderMap::new();
            headers.insert(
                axum::http::header::CONTENT_TYPE,
                // Static constant; from_static is infallible for a valid value.
                HeaderValue::from_static("application/a2a+json"),
            );
            headers.insert(
                axum::http::header::CACHE_CONTROL,
                HeaderValue::from_static("max-age=300"),
            );
            headers.insert(axum::http::header::ETAG, etag);
            (headers, Json(card_value)).into_response()
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "error": "card version produces an invalid ETag header value"
            })),
        )
            .into_response(),
    }
}

pub async fn handle_extended_agent_card(State(state): State<AppState>) -> impl IntoResponse {
    // Clone the card and drop the read guard before serializing so concurrent
    // writers are not blocked while the response is assembled.
    let card = {
        let card = state.read_agent_card();
        (*card).clone()
    };
    record_response(&card, card_metadata(&card), extended_card_body)
}

// region:    --- Support

/// The error metadata naming one agent card record.
fn card_metadata(card: &AgentCard) -> Value {
    json!({"agentName": card.name, "version": card.version})
}

/// The extended agent card body for one serialized card record.
fn extended_card_body(card_value: Value) -> Value {
    json!({
        "agentCard": card_value,
        "extendedCapabilities": {
            "streaming": true,
            "pushNotifications": false,
            "subscribeToTask": true,
            "listTasks": true,
        },
        "provider": {
            "organization": "nu-agent",
            "url": "https://github.com/ck3mp3r/nu-agent",
        },
    })
}

// endregion: --- Support

// region:    --- Tests
#[cfg(test)]
#[path = "../../../test/server/agent_card_record.rs"]
mod agent_card_record_test;
// endregion: --- Tests

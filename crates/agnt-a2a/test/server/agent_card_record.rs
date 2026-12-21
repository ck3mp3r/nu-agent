//! The agent card sites answer a card they cannot serialize with a server
//! fault naming the card, never a 200 body that carries a `null` card.

use axum::Json;
use axum::http::StatusCode;
use serde::{Serialize, Serializer};
use serde_json::Value;

use super::{card_metadata, extended_card_body};
use crate::AgentCard;
use crate::server::response::{record_response, serialize_record};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the agent card cannot serialize on the card path, THEN the answer SHALL
/// be HTTP 500 naming the card and SHALL NOT carry a card body.
#[test]
fn test_server_agent_card_unserializable_http_500() -> Result<()> {
    // -- Setup & Fixtures
    let card = test_card();

    // -- Exec
    let (status, (_, Json(body))) = match serialize_record(&Unserializable, card_metadata(&card)) {
        Ok(value) => {
            return Err(
                format!("a card that cannot serialize must not yield a value: {value}").into(),
            );
        }
        Err(mapped) => *mapped,
    };

    // -- Check
    assert_card_fault(status, &body);
    assert!(
        body.get("agentCard").is_none(),
        "the error body carries no card payload"
    );
    Ok(())
}

/// WHEN the extended agent card cannot serialize, THEN the answer SHALL be HTTP
/// 500 naming the card and SHALL NOT carry an extended card body.
#[test]
fn test_server_agent_card_extended_unserializable_http_500() -> Result<()> {
    // -- Setup & Fixtures
    let card = test_card();

    // -- Exec
    let (status, (_, Json(body))) =
        record_response(&Unserializable, card_metadata(&card), extended_card_body);

    // -- Check
    assert_card_fault(status, &body);
    assert!(
        body.get("agentCard").is_none(),
        "the extended body would carry a null card"
    );
    assert!(
        body.get("extendedCapabilities").is_none(),
        "the extended body is not a success answer"
    );
    Ok(())
}

/// WHEN the agent card serializes on the card path, THEN the answer SHALL carry
/// the card payload.
#[test]
fn test_server_agent_card_serializable_value() -> Result<()> {
    // -- Setup & Fixtures
    let card = test_card();

    // -- Exec
    let value = serialize_record(&card, card_metadata(&card))
        .map_err(|_| "a plain agent card should serialize")?;

    // -- Check
    assert_eq!(value["name"], "test-agent");
    Ok(())
}

/// WHEN the extended agent card serializes, THEN the answer SHALL be HTTP 200
/// with the card inside the extended body.
#[test]
fn test_server_agent_card_extended_serializable_http_200() -> Result<()> {
    // -- Setup & Fixtures
    let card = test_card();

    // -- Exec
    let (status, (_, Json(body))) =
        record_response(&card, card_metadata(&card), extended_card_body);

    // -- Check
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["agentCard"]["name"], "test-agent");
    assert_eq!(body["extendedCapabilities"]["streaming"], true);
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

/// An agent card with the fields the error metadata names.
fn test_card() -> AgentCard {
    AgentCard {
        name: "test-agent".into(),
        version: "1.0".into(),
        ..Default::default()
    }
}

/// Assert the mapped answer for one agent card that cannot be serialized.
fn assert_card_fault(status: StatusCode, body: &Value) {
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "a card that cannot be serialized is a server fault"
    );
    assert_eq!(body["error"]["code"], 500);
    assert_eq!(body["error"]["status"], "INTERNAL_ERROR");
    assert_eq!(body["error"]["details"][0]["reason"], "INTERNAL_ERROR");
    assert_eq!(
        body["error"]["details"][0]["metadata"]["agentName"],
        "test-agent"
    );
    assert_eq!(body["error"]["details"][0]["metadata"]["version"], "1.0");
    let message = body["error"]["message"].as_str().unwrap_or("");
    assert!(
        !message.contains("injected serialization failure"),
        "the serde fault text must not reach the client, got: {message}"
    );
}

// endregion: --- Test Support

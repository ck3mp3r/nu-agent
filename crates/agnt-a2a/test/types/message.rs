use super::*;
use serde_json::json;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Message
// ---------------------------------------------------------------------------

#[test]
fn message_roundtrip() -> Result<()> {
    let msg = Message {
        role: Role::User,
        parts: vec![
            Part::Text {
                text: "Hello".to_string(),
            },
            Part::Data {
                data: DataContent {
                    media_type: "application/json".to_string(),
                    schema: json!({"key": 1}),
                },
            },
        ],
        message_id: uuid::Uuid::new_v4().to_string(),
        extensions: None,
        metadata: None,
    };

    let json = serde_json::to_value(&msg)?;
    assert_eq!(json["role"], "ROLE_USER");
    assert_eq!(json["parts"][0]["text"], "Hello");
    assert!(
        json["parts"][0].get("type").is_none(),
        "untagged Part should not have a type key"
    );
    assert_eq!(json["parts"][1]["data"]["mediaType"], "application/json");

    let back: Message = serde_json::from_value(json)?;
    assert_eq!(back, msg);
    Ok(())
}

#[test]
fn message_deserialize_legacy_role_spellings_errs() -> Result<()> {
    // -- Setup & Fixtures
    // A2A v1.0.0 §5.5 pins enum acceptance to the proto names; the v0.3.0
    // lowercase spellings are not in Appendix A.
    let cases = ["user", "agent"];

    // -- Exec & Check
    for wire in cases {
        let payload = json!({
            "role": wire,
            "parts": [{"type": "text", "text": "hi"}],
            "messageId": "msg-legacy",
        });
        let result = serde_json::from_value::<Message>(payload);
        assert!(
            result.is_err(),
            "the legacy spelling {wire} must not deserialize"
        );
    }
    Ok(())
}

#[test]
fn message_deserialize_spec_role_spellings() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [("ROLE_USER", Role::User), ("ROLE_AGENT", Role::Agent)];

    // -- Exec & Check
    for (wire, expected) in cases {
        let payload = json!({
            "role": wire,
            "parts": [{"type": "text", "text": "hi"}],
            "messageId": "msg-spec",
        });
        let msg: Message = serde_json::from_value(payload)?;
        assert_eq!(msg.role, expected);
    }
    Ok(())
}

#[test]
fn message_deserialize_empty_parts_errs_naming_field() -> Result<()> {
    // -- Setup & Fixtures
    // A2A spec §5.7: a required array carries at least one element, and §2.2
    // defines a message as one or more Parts.
    let payload = json!({
        "role": "ROLE_USER",
        "parts": [],
        "messageId": "msg-empty-parts",
    });

    // -- Exec
    let result = serde_json::from_value::<Message>(payload);

    // -- Check
    let Err(err) = result else {
        return Err("a message with no parts must not deserialize".into());
    };
    assert!(
        err.to_string().contains("parts"),
        "the serde error names the field: {err}"
    );
    Ok(())
}

#[test]
fn message_deserialize_one_part_ok() -> Result<()> {
    // -- Setup & Fixtures
    let payload = json!({
        "role": "ROLE_USER",
        "parts": [{"type": "text", "text": "hi"}],
        "messageId": "msg-one-part",
    });

    // -- Exec
    let msg: Message = serde_json::from_value(payload)?;

    // -- Check
    assert_eq!(msg.parts.len(), 1);
    Ok(())
}

#[test]
fn message_exact_json() -> Result<()> {
    let json_str =
        r#"{"role":"ROLE_AGENT","parts":[{"type":"text","text":"Sure!"}],"messageId":"msg-1"}"#;
    let msg: Message = serde_json::from_str(json_str)?;
    assert_eq!(msg.role, Role::Agent);
    assert_eq!(msg.parts.len(), 1);
    assert_eq!(msg.message_id, "msg-1");
    assert_eq!(
        msg.parts[0],
        Part::Text {
            text: "Sure!".to_string()
        }
    );
    Ok(())
}

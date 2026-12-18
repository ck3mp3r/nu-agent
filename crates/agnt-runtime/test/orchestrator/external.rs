//! The wire shape the projection records serialize.
//!
//! The transport's own encoding is the ground truth: a dispatched record block
//! is read by agents that speak that dialect, so a record must serialize exactly
//! as the protocol value it projects. These tests assert the JSON, never the
//! rendered prose.

use chrono::{DateTime, Utc};
use serde_json::json;

use crate::orchestrator::external::{
    A2aTaskRecord, BindingRefusal, CompletionPrompt, ExternalArtifact, ExternalCompletion,
    ExternalDataContent, ExternalFileContent, ExternalMessage, ExternalPart, ExternalRole,
    ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Parts
// ---------------------------------------------------------------------------

/// WHEN a text part serializes, THE JSON SHALL be `{"text": …}`.
#[test]
fn test_external_part_serialization_matches_wire_text() -> Result<()> {
    // -- Exec
    let value = serde_json::to_value(ExternalPart::Text {
        text: "hello".to_string(),
    })?;

    // -- Check
    assert_eq!(value, json!({"text": "hello"}));
    Ok(())
}

/// WHEN a file part serializes, THE JSON SHALL wrap the content under `file`
/// with the wire's `mediaType` key.
#[test]
fn test_external_part_serialization_matches_wire_file() -> Result<()> {
    // -- Exec
    let value = serde_json::to_value(ExternalPart::File {
        file: ExternalFileContent {
            url: "https://peer/data.csv".to_string(),
            filename: "data.csv".to_string(),
            media_type: "text/csv".to_string(),
        },
    })?;

    // -- Check
    assert_eq!(
        value,
        json!({
            "file": {
                "url": "https://peer/data.csv",
                "filename": "data.csv",
                "mediaType": "text/csv"
            }
        })
    );
    Ok(())
}

/// WHEN a data part serializes, THE JSON SHALL wrap the content under `data`
/// with the wire's `mediaType` key.
#[test]
fn test_external_part_serialization_matches_wire_data() -> Result<()> {
    // -- Exec
    let value = serde_json::to_value(ExternalPart::Data {
        data: ExternalDataContent {
            media_type: "application/json".to_string(),
            schema: json!({"rows": 2}),
        },
    })?;

    // -- Check
    assert_eq!(
        value,
        json!({
            "data": {
                "mediaType": "application/json",
                "schema": {"rows": 2}
            }
        })
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Enumerated vocabularies
// ---------------------------------------------------------------------------

/// WHEN a message role serializes, THE string SHALL be the wire's `ROLE_*`.
#[test]
fn test_external_role_serialization_matches_wire() -> Result<()> {
    // -- Exec & Check
    assert_eq!(
        serde_json::to_value(ExternalRole::User)?,
        json!("ROLE_USER")
    );
    assert_eq!(
        serde_json::to_value(ExternalRole::Agent)?,
        json!("ROLE_AGENT")
    );
    Ok(())
}

/// WHEN a task state serializes, THE string SHALL be the wire's `TASK_STATE_*`.
#[test]
fn test_external_task_state_serialization_matches_wire() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (ExternalTaskState::Unspecified, "TASK_STATE_UNSPECIFIED"),
        (ExternalTaskState::Submitted, "TASK_STATE_SUBMITTED"),
        (ExternalTaskState::Working, "TASK_STATE_WORKING"),
        (
            ExternalTaskState::InputRequired,
            "TASK_STATE_INPUT_REQUIRED",
        ),
        (ExternalTaskState::Completed, "TASK_STATE_COMPLETED"),
        (ExternalTaskState::Failed, "TASK_STATE_FAILED"),
        (ExternalTaskState::Canceled, "TASK_STATE_CANCELED"),
        (ExternalTaskState::Rejected, "TASK_STATE_REJECTED"),
        (ExternalTaskState::AuthRequired, "TASK_STATE_AUTH_REQUIRED"),
    ];

    // -- Exec & Check
    for (state, expected) in cases {
        assert_eq!(
            serde_json::to_value(state)?,
            json!(expected),
            "{state:?} must serialize as its wire value"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Keys and casing
// ---------------------------------------------------------------------------

/// WHEN the records serialize, THE identity keys SHALL be the wire's names:
/// `messageId`, `artifactId`, `contextId`, `parentTaskId`, and `created_at` —
/// which the wire does not rename.
#[test]
fn test_external_ids_serialize_with_wire_casing() -> Result<()> {
    // -- Setup & Fixtures
    let record = full_record()?;

    // -- Exec
    let value = serde_json::to_value(&record)?;

    // -- Check
    assert_eq!(value["contextId"], json!("ctx-42"));
    assert_eq!(value["parentTaskId"], json!("parent-1"));
    assert!(
        value.get("context_id").is_none() && value.get("parent_task_id").is_none(),
        "the snake_case keys must not appear: {value}"
    );
    assert_eq!(value["status"]["message"]["messageId"], json!("msg-1"));
    assert_eq!(value["artifacts"][0]["artifactId"], json!("artifact-1"));
    assert!(
        value.get("artifacts").is_some() && value["artifacts"][0].get("artifact_id").is_none(),
        "the artifact id key is the wire's: {value}"
    );
    assert!(
        value.get("created_at").is_some(),
        "the wire keeps created_at's snake case: {value}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Timestamps
// ---------------------------------------------------------------------------

/// WHEN either instant serializes, THE string SHALL be RFC 3339 with
/// millisecond precision and a fixed `Z`.
#[test]
fn test_external_timestamps_serialize_millis_z() -> Result<()> {
    // -- Setup & Fixtures
    let record = full_record()?;

    // -- Exec
    let value = serde_json::to_value(&record)?;

    // -- Check
    assert_eq!(
        value["status"]["timestamp"],
        json!("2023-11-14T22:13:20.000Z")
    );
    assert_eq!(value["created_at"], json!("2023-11-14T22:13:20.000Z"));
    Ok(())
}

// ---------------------------------------------------------------------------
// Absence
// ---------------------------------------------------------------------------

/// WHEN an optional field is None, THE key SHALL be omitted, exactly where the
/// wire omits it.
#[test]
fn test_external_optional_fields_omitted_when_none() -> Result<()> {
    // -- Setup & Fixtures: a record whose every optional field is absent.
    let record = ExternalTaskRecord {
        id: "task-1".to_string(),
        context_id: None,
        parent_task_id: None,
        status: ExternalTaskStatus {
            state: ExternalTaskState::Completed,
            timestamp: instant()?,
            message: None,
        },
        history: None,
        artifacts: vec![ExternalArtifact {
            artifact_id: "artifact-1".to_string(),
            name: None,
            parts: vec![ExternalPart::Text {
                text: "done".to_string(),
            }],
            metadata: None,
        }],
        created_at: None,
        metadata: None,
    };

    // -- Exec
    let value = serde_json::to_value(&record)?;
    let message = ExternalMessage {
        role: ExternalRole::User,
        parts: vec![ExternalPart::Text {
            text: "hi".to_string(),
        }],
        message_id: "msg-1".to_string(),
        extensions: None,
        metadata: None,
    };
    let message_value = serde_json::to_value(&message)?;

    // -- Check: every absent key is gone, never null.
    for key in [
        "contextId",
        "parentTaskId",
        "history",
        "created_at",
        "metadata",
    ] {
        assert!(
            value.get(key).is_none(),
            "{key} must be omitted when absent: {value}"
        );
    }
    assert!(
        value["status"].get("message").is_none(),
        "an absent status message is omitted: {value}"
    );
    assert!(
        value["artifacts"][0].get("name").is_none()
            && value["artifacts"][0].get("metadata").is_none(),
        "absent artifact fields are omitted: {value}"
    );
    for key in ["extensions", "metadata"] {
        assert!(
            message_value.get(key).is_none(),
            "{key} must be omitted when absent: {message_value}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Round trip
// ---------------------------------------------------------------------------

/// WHEN a record round-trips through its own serialization, THE value SHALL be
/// preserved field for field.
#[test]
fn test_external_task_record_round_trips() -> Result<()> {
    // -- Setup & Fixtures
    let record = full_record()?;

    // -- Exec
    let json = serde_json::to_string(&record)?;
    let parsed: ExternalTaskRecord = serde_json::from_str(&json)?;

    // -- Check
    assert_eq!(parsed, record);
    Ok(())
}

// ---------------------------------------------------------------------------
// Identifier binding
// ---------------------------------------------------------------------------

/// WHEN the carried record names another task than the completion does, THEN
/// the composition boundary SHALL refuse it: no record and no payload is
/// produced from a spliced snapshot.
#[test]
fn test_external_completion_refuses_a_record_naming_another_task() -> Result<()> {
    // -- Setup & Fixtures
    let completion = completion_with("task-a", "task-b", None)?;

    // -- Exec & Check
    assert_eq!(
        completion.binding(),
        Err(BindingRefusal::TaskId),
        "a record naming another task does not bind"
    );
    assert!(
        completion.record().is_err(),
        "a spliced snapshot produces no record"
    );
    assert!(
        completion.payload_json().is_none(),
        "a spliced snapshot produces no turn payload"
    );
    Ok(())
}

/// WHEN a message id on the carried record names the task itself, THEN the
/// boundary SHALL refuse it: an id belongs to one record, and the observed
/// splice put a task id where a message id belongs.
#[test]
fn test_external_completion_refuses_a_message_id_naming_the_task() -> Result<()> {
    // -- Setup & Fixtures
    let completion = completion_with("task-a", "task-a", Some("task-a"))?;

    // -- Exec & Check
    assert_eq!(
        completion.binding(),
        Err(BindingRefusal::MessageId),
        "a status message id naming the task does not bind"
    );
    assert!(completion.record().is_err());
    assert!(completion.payload_json().is_none());
    Ok(())
}

/// WHILE every identifier binds, THE composition boundary SHALL produce the
/// record and the payload exactly as it did before.
#[test]
fn test_external_completion_produces_record_and_payload_when_bound() -> Result<()> {
    // -- Setup & Fixtures
    let completion = ExternalCompletion {
        task_id: "task-42".to_string(),
        agent_label: "peer-agent".to_string(),
        task: full_record()?,
    };

    // -- Exec
    let record = completion.record()?;
    let payload = completion
        .payload_json()
        .ok_or("a bound record serializes")?;

    // -- Check
    assert_eq!(completion.binding(), Ok(()));
    assert_eq!(record.task.id, "task-42", "the record travels whole");
    assert_eq!(record.agent_label, "peer-agent");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&payload)?,
        serde_json::to_value(&record)?,
        "the payload is the row's own record, serialized once"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The completion's prompt
// ---------------------------------------------------------------------------

/// WHEN a completion's record carries a long task id, THE turn's prompt SHALL
/// name the short id, the peer and the state, in one sentence.
#[test]
fn test_external_completion_prompt_names_the_task_the_peer_and_the_state() -> Result<()> {
    // -- Setup & Fixtures: the record's id is longer than the short prefix.
    let record = task_record(
        "afa1fbf3-1111-2222-3333-444444444444",
        ExternalTaskState::Rejected,
    )?;

    // -- Exec
    let prompt = record.prompt_text();

    // -- Check
    assert_eq!(prompt, "[A2A] Task afa1fbf3 by peer: REJECTED.");
    Ok(())
}

/// WHEN any of the nine states is carried, THE turn's prompt SHALL name it in its
/// short uppercase form, read through the enum.
#[test]
fn test_external_completion_prompt_labels_every_state() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (ExternalTaskState::Unspecified, "UNSPECIFIED"),
        (ExternalTaskState::Submitted, "SUBMITTED"),
        (ExternalTaskState::Working, "WORKING"),
        (ExternalTaskState::InputRequired, "INPUT_REQUIRED"),
        (ExternalTaskState::Completed, "COMPLETED"),
        (ExternalTaskState::Failed, "FAILED"),
        (ExternalTaskState::Canceled, "CANCELED"),
        (ExternalTaskState::Rejected, "REJECTED"),
        (ExternalTaskState::AuthRequired, "AUTH_REQUIRED"),
    ];

    // -- Exec & Check
    for (state, label) in cases {
        let record = task_record("task-2", state)?;
        assert_eq!(
            record.prompt_text(),
            format!("[A2A] Task task-2 by peer: {label}."),
            "{state:?} must render its short label"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// A completion record whose task names `id`, whose state is `state`, and whose
/// peer is labelled `peer`.
fn task_record(id: &str, state: ExternalTaskState) -> Result<A2aTaskRecord> {
    let mut task = full_record()?;
    task.id = id.to_string();
    task.status.state = state;
    Ok(A2aTaskRecord {
        task,
        agent_label: "peer".to_string(),
    })
}

/// A terminal completion naming `task_id` whose carried record names
/// `record_id`, with its status message named `message_id` when one is given.
fn completion_with(
    task_id: &str,
    record_id: &str,
    message_id: Option<&str>,
) -> Result<ExternalCompletion> {
    let mut task = full_record()?;
    task.id = record_id.to_string();
    task.status.message = message_id.map(|message_id| ExternalMessage {
        role: ExternalRole::Agent,
        parts: vec![ExternalPart::Text {
            text: "done".to_string(),
        }],
        message_id: message_id.to_string(),
        extensions: None,
        metadata: None,
    });
    Ok(ExternalCompletion {
        task_id: task_id.to_string(),
        agent_label: "peer".to_string(),
        task,
    })
}

/// The instant the wire renders as `2023-11-14T22:13:20.000Z`.
fn instant() -> Result<DateTime<Utc>> {
    DateTime::from_timestamp(1_700_000_000, 0).ok_or("valid timestamp".into())
}

/// A record with every field populated, its parts using every kind.
fn full_record() -> Result<ExternalTaskRecord> {
    let mut metadata = std::collections::HashMap::new();
    metadata.insert("trace".to_string(), json!("abc-123"));

    Ok(ExternalTaskRecord {
        id: "task-42".to_string(),
        context_id: Some("ctx-42".to_string()),
        parent_task_id: Some("parent-1".to_string()),
        status: ExternalTaskStatus {
            state: ExternalTaskState::Completed,
            timestamp: instant()?,
            message: Some(ExternalMessage {
                role: ExternalRole::Agent,
                parts: vec![ExternalPart::Text {
                    text: "done".to_string(),
                }],
                message_id: "msg-1".to_string(),
                extensions: None,
                metadata: None,
            }),
        },
        history: Some(vec![ExternalMessage {
            role: ExternalRole::User,
            parts: vec![ExternalPart::Text {
                text: "do it".to_string(),
            }],
            message_id: "msg-2".to_string(),
            extensions: None,
            metadata: None,
        }]),
        artifacts: vec![ExternalArtifact {
            artifact_id: "artifact-1".to_string(),
            name: Some("result".to_string()),
            parts: vec![
                ExternalPart::File {
                    file: ExternalFileContent {
                        url: "https://peer/out.txt".to_string(),
                        filename: "out.txt".to_string(),
                        media_type: "text/plain".to_string(),
                    },
                },
                ExternalPart::Data {
                    data: ExternalDataContent {
                        media_type: "application/json".to_string(),
                        schema: json!({"ok": true}),
                    },
                },
            ],
            metadata: None,
        }],
        created_at: Some(instant()?),
        metadata: Some(metadata),
    })
}

// endregion: --- Test Support

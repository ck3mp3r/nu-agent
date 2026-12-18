//! The A2A completion row: the one derivation both surfaces draw.
//!
//! Every fixture is built from the wire shape the record deserializes, so the
//! drawer reads typed fields and enum values only: it never inspects a rendered
//! or stored string.

use agnt_kernel::{A2aTaskRecord, ExternalTaskState};

use crate::transcript::fold::a2a_completion_row;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the record carries a short id and a completed state, THE row SHALL name
/// the task, the peer and the state, and nothing else.
#[test]
fn test_transcript_fold_a2a_row_reads_the_typed_fields() -> Result<()> {
    // -- Setup & Fixtures
    let record = record("task-2", "agent-b", ExternalTaskState::Completed)?;

    // -- Exec
    let row = a2a_completion_row(&record);

    // -- Check
    assert_eq!(row, "[A2A] Task task-2 by agent-b: COMPLETED.");
    Ok(())
}

/// WHEN the task id is longer than a short sha, THE row SHALL render its first 8
/// bytes only.
#[test]
fn test_transcript_fold_a2a_row_truncates_the_id_to_eight_bytes() -> Result<()> {
    // -- Setup & Fixtures
    let record = record(
        "afa1fbf3-1111-2222-3333-444444444444",
        "lucy",
        ExternalTaskState::Rejected,
    )?;
    assert!(record.task.id.len() > 8, "the fixture is a long id");

    // -- Exec
    let row = a2a_completion_row(&record);

    // -- Check
    assert_eq!(row, "[A2A] Task afa1fbf3 by lucy: REJECTED.");
    Ok(())
}

/// WHEN any of the nine states is carried, THE row SHALL label it in its short
/// uppercase form, read through the enum.
#[test]
fn test_transcript_fold_a2a_row_labels_every_state() -> Result<()> {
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
        let record = record("task-2", "agent-b", state)?;
        assert_eq!(
            a2a_completion_row(&record),
            format!("[A2A] Task task-2 by agent-b: {label}."),
            "{state:?} must render its short label"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// A record whose task names `id` and whose state is `state`.
fn record(id: &str, agent_label: &str, state: ExternalTaskState) -> Result<A2aTaskRecord> {
    let wire = serde_json::json!({
        "task": {
            "id": id,
            "status": { "state": state, "timestamp": "2023-11-14T22:13:20.000Z" },
            "artifacts": [],
        },
        "agent_label": agent_label,
    });
    Ok(serde_json::from_value(wire)?)
}

// endregion: --- Test Support

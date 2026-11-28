//! `A2aTaskRecord::display_line` — the one derivation of an A2A completion row.
//!
//! Every fixture is built from typed fields and enum values. The derivation
//! reads the record; it never inspects a rendered or stored string.

use crate::a2a::{A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus};
use crate::records::SessionRecord;

use crate::test_support::Result;

// ---------------------------------------------------------------------------
// The line
// ---------------------------------------------------------------------------

/// WHEN the record carries a short id and a completed state, THE line SHALL name
/// the task, the peer and the state, and nothing else.
#[test]
fn test_records_a2a_display_line_reads_the_typed_fields() -> Result<()> {
    // -- Setup & Fixtures
    let record = record("task-2", "agent-b", ExternalTaskState::Completed)?;

    // -- Exec
    let line = record.display_line();

    // -- Check
    assert_eq!(line, "[A2A] Task task-2 by agent-b: COMPLETED.");
    Ok(())
}

/// WHEN the task id is longer than a short sha, THE line SHALL render its first
/// 8 bytes only.
#[test]
fn test_records_a2a_display_line_truncates_the_id_to_eight_bytes() -> Result<()> {
    // -- Setup & Fixtures
    let record = record(
        "afa1fbf3-1111-2222-3333-444444444444",
        "lucy",
        ExternalTaskState::Rejected,
    )?;
    assert!(record.task.id.len() > 8, "the fixture is a long id");

    // -- Exec
    let line = record.display_line();

    // -- Check
    assert_eq!(line, "[A2A] Task afa1fbf3 by lucy: REJECTED.");
    Ok(())
}

/// WHEN any of the nine states is carried, THE line SHALL label it in its short
/// uppercase form, read through the enum.
#[test]
fn test_records_a2a_display_line_labels_every_state() -> Result<()> {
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
            record.display_line(),
            format!("[A2A] Task task-2 by agent-b: {label}."),
            "{state:?} must render its short label"
        );
    }
    Ok(())
}

/// WHEN the record is published as a session record, THE stream SHALL carry the
/// typed data unchanged: the line is derived, never carried.
#[test]
fn test_records_a2a_task_record_carries_the_task_and_the_label() -> Result<()> {
    // -- Setup & Fixtures
    let record = record("task-2", "agent-b", ExternalTaskState::Completed)?;

    // -- Exec
    let published = SessionRecord::A2aTask(record.clone());

    // -- Check
    let SessionRecord::A2aTask(carried) = published else {
        return Err("the record is an A2aTask variant".into());
    };
    assert_eq!(carried, record);
    assert_eq!(carried.agent_label, "agent-b");
    assert_eq!(carried.task.id, "task-2");
    Ok(())
}

// region:    --- Test Support

/// A record whose task names `id` and whose state is `state`.
fn record(id: &str, agent_label: &str, state: ExternalTaskState) -> Result<A2aTaskRecord> {
    let timestamp = chrono::DateTime::from_timestamp(1_700_000_000, 0).ok_or("valid timestamp")?;
    Ok(A2aTaskRecord {
        task: ExternalTaskRecord {
            id: id.to_string(),
            context_id: None,
            parent_task_id: None,
            status: ExternalTaskStatus {
                state,
                timestamp,
                message: None,
            },
            history: None,
            artifacts: Vec::new(),
            created_at: None,
            metadata: None,
        },
        agent_label: agent_label.to_string(),
    })
}

// endregion: --- Test Support

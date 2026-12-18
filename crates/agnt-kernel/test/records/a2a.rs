//! The A2A task record: the data a session stream carries for a peer task.
//!
//! Every fixture is built from typed fields and enum values.

use crate::a2a::{A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus};
use crate::records::SessionRecord;

use crate::test_support::Result;

/// WHEN the record is published as a session record, THE stream SHALL carry the
/// typed data unchanged: the row is derived, never carried.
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

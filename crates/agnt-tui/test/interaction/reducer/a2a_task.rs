use super::*;

use agnt_runtime::protocol::events::{
    A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};

/// WHEN a surface folds a session record that carries a peer task, THE transcript
/// SHALL gain exactly one user row, and that row's text SHALL be the record's own
/// derivation — the drawer reads the record, never a stored line.
#[test]
fn test_interaction_reducer_a2a_task_pushes_one_derived_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    let record = peer_task()?;

    // -- Exec
    let changed = reduce_ui(&mut state, SessionRecord::A2aTask(record.clone()));

    // -- Check: one row, its text derived from the record, stamped with the fold.
    assert!(changed, "folding a task record changes the surface");
    let rows = user_messages(&state);
    assert_eq!(rows.len(), 1, "one record draws one row");
    assert_eq!(rows[0].markdown, record.display_line());
    assert_eq!(rows[0].markdown, "[A2A] Task afa1fbf3 by lucy: REJECTED.");
    assert!(
        rows[0].timestamp_millis.is_some(),
        "the row carries the fold's instant"
    );
    assert!(
        rows[0].model.is_none() && rows[0].agent.is_none(),
        "the drawer knows no model or persona identity"
    );
    Ok(())
}

// region:    --- Test Support

/// Every user message row in the transcript, in order.
fn user_messages(state: &AppState) -> Vec<MessageEntry> {
    state
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Message(message) if message.role == MessageRole::User => {
                Some(message.clone())
            }
            _ => None,
        })
        .collect()
}

/// A peer task that reached a terminal state, with a long id so the derivation's
/// truncation shows in the drawn line.
fn peer_task() -> Result<A2aTaskRecord> {
    let timestamp = chrono::DateTime::from_timestamp(1_700_000_000, 0).ok_or("valid timestamp")?;
    Ok(A2aTaskRecord {
        task: ExternalTaskRecord {
            id: "afa1fbf3-1111-2222-3333-444444444444".to_string(),
            context_id: None,
            parent_task_id: None,
            status: ExternalTaskStatus {
                state: ExternalTaskState::Rejected,
                timestamp,
                message: None,
            },
            history: None,
            artifacts: Vec::new(),
            created_at: None,
            metadata: None,
        },
        agent_label: "lucy".to_string(),
    })
}

// endregion: --- Test Support

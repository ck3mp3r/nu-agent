//! A completion record replayed through hydration: one user row, its text the
//! record's own derivation, and never the trigger message it replaced.

use super::*;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_runtime::protocol::events::{
    A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};

/// The trigger message the completion turn ran: the text the store kept before
/// the record existed. It must paint no row of its own.
const TRIGGER: &str = "{\"id\":\"afa1fbf3-1111-2222-3333-444444444444\",\"status\":{\"state\":\"TASK_STATE_REJECTED\"}}";

/// WHEN a replayed snapshot carries a completion record, THE hydrating surface
/// SHALL draw exactly one user row, whose text is the record's `display_line()`,
/// and SHALL NOT paint the trigger text it replaced.
#[test]
fn a2a_completion_replays_as_one_derived_user_row() -> Result<()> {
    // -- Setup & Fixtures: one persisted completion turn.
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    let record = peer_task()?;
    let mut trigger = UiMessageSnapshot::new("user", TRIGGER);
    trigger.a2a_task = Some(record.clone());

    // -- Exec
    coordinator.hydrate_transcript_from_messages(
        vec![trigger, UiMessageSnapshot::new("assistant", "the reply")],
        None,
    );

    // -- Check: one user row, its text the record's derivation.
    let rows: Vec<String> = coordinator
        .state()
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Message(message) if message.role == MessageRole::User => {
                Some(entry_text(entry))
            }
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 1, "one completion turn, one user row: {rows:?}");
    assert_eq!(rows[0], record.display_line());
    assert_eq!(rows[0], "[A2A] Task afa1fbf3 by lucy: REJECTED.");
    assert!(
        !rows.iter().any(|row| row == TRIGGER),
        "the trigger text paints nothing: {rows:?}"
    );
    Ok(())
}

// region:    --- Test Support

/// A peer task that reached a terminal state, with a long id so the derived
/// line's truncation shows in the drawn row.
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

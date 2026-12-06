//! The A2A completion fact: one stored record per completion turn, projected
//! back as the record variant the live surface folds — never a prompt of the
//! stored text.

use super::*;
use crate::session::settle::{FactStore, SettleInput};
use crate::session::{RigStoreConfig, StoreType};
use agnt_storage::MessageKey;

use crate::protocol::events::{
    A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus, SessionRecord,
};

/// The submit instant the fixture records for its turns.
const SUBMITTED: i64 = 1_790_974_800_000;

/// The trigger message a completion turn runs: the text the dispatch persisted
/// before the record existed. The row must never replay from it again.
const TRIGGER: &str = "{\"id\":\"afa1fbf3-1111-2222-3333-444444444444\",\"status\":{\"state\":\"TASK_STATE_REJECTED\"}}";

/// Seed `session_id`'s log with `messages` and answer the keys rig gave them.
async fn seed(
    rig: &RigStoreConfig,
    session_id: &str,
    messages: Vec<Message>,
) -> Result<Vec<MessageKey>> {
    let store = rig.open(session_id).await?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.extend(messages);
    rig_memory::save(&*store, session_id, &mut conversation)?;
    let saved = rig_memory::load(&*store, session_id)?;
    Ok(crate::session::settle::entry_keys(saved.entries()))
}

/// The projected record log of `session_id`, read back as a reload reads it.
async fn reload(rig: &RigStoreConfig, session_id: &str) -> Result<Vec<SessionRecord>> {
    let store = rig.open(session_id).await?;
    let (entries, statuses, error_kinds, turns, completions) =
        crate::session::resolver::read_entries(rig, &store, session_id).await?;
    let snapshots = crate::session::resolver::hydrate_transcript_messages(
        &entries,
        std::path::Path::new("/tmp"),
        &statuses,
        &error_kinds,
        &turns,
        &completions,
        &std::collections::HashMap::new(),
    );
    Ok(crate::protocol::contracts::project_snapshots(snapshots).0)
}

/// WHEN the store holds a completion fact behind a turn, THE projection SHALL
/// carry exactly one `A2aTask` row equal to the stored record, at the position
/// its turn occupies, and SHALL NOT paint that turn's trigger text.
#[tokio::test]
async fn reload_projects_the_completion_record_in_place_of_its_prompt() -> Result<()> {
    // -- Setup & Fixtures: a completion turn, its trigger message settled with
    // its record.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-a2a-completion";
    let keys = seed(
        &rig,
        session_id,
        vec![Message::user(TRIGGER), Message::assistant("the reply")],
    )
    .await?;
    let record = peer_task()?;
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: SUBMITTED,
            keys: Some(keys),
            records: &[],
            a2a_task: Some(record.clone()),
        })
        .await?;

    // -- Exec
    let records = reload(&rig, session_id).await?;

    // -- Check: one record row, the stored record whole, where its turn sits.
    let projected: Vec<&A2aTaskRecord> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::A2aTask(record) => Some(record),
            _ => None,
        })
        .collect();
    assert_eq!(projected.len(), 1, "one completion turn, one record row");
    assert_eq!(
        projected[0], &record,
        "the persisted fact round-trips losslessly"
    );
    assert!(
        matches!(records.first(), Some(SessionRecord::A2aTask(_))),
        "the row sits where its turn does: {records:?}"
    );

    // -- Check: the trigger text paints no row of its own.
    assert!(
        !records.iter().any(
            |record| matches!(record, SessionRecord::Prompt(prompt) if prompt.text == TRIGGER)
        ),
        "the trigger prompt is suppressed: {records:?}"
    );
    Ok(())
}

/// WHEN a completion turn's fact lands on the second turn, THE projection SHALL
/// attach it to that turn's row only: the first turn stays a plain prompt.
#[tokio::test]
async fn reload_joins_the_record_to_its_own_turn_only() -> Result<()> {
    // -- Setup & Fixtures: turn 1 without a record, turn 2 with one.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-a2a-completion-turn";
    let first_keys = seed(
        &rig,
        session_id,
        vec![
            Message::user("the first prompt"),
            Message::assistant("first"),
        ],
    )
    .await?;
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: SUBMITTED,
            keys: Some(first_keys.clone()),
            records: &[],
            a2a_task: None,
        })
        .await?;
    let saved = seed(
        &rig,
        session_id,
        vec![Message::user(TRIGGER), Message::assistant("second")],
    )
    .await?;
    let record = peer_task()?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: SUBMITTED,
            keys: Some(saved[first_keys.len()..].to_vec()),
            records: &[],
            a2a_task: Some(record.clone()),
        })
        .await?;

    // -- Exec
    let records = reload(&rig, session_id).await?;

    // -- Check: the first turn's prompt stands; the second turn is the record.
    let prompts: Vec<&str> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        prompts,
        vec!["the first prompt"],
        "only the record-less turn keeps its prompt row"
    );
    let projected: Vec<&A2aTaskRecord> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::A2aTask(record) => Some(record),
            _ => None,
        })
        .collect();
    assert_eq!(projected, vec![&record], "one record, on its own turn");
    Ok(())
}

/// WHEN the store holds no completion fact, THE projection SHALL behave as
/// today: the turn's own prompt row, and no record row.
#[tokio::test]
async fn reload_without_a_completion_fact_keeps_the_prompt_row() -> Result<()> {
    // -- Setup & Fixtures: the same turn, settled without a record.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-a2a-completion-absent";
    let keys = seed(
        &rig,
        session_id,
        vec![Message::user(TRIGGER), Message::assistant("the reply")],
    )
    .await?;
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: SUBMITTED,
            keys: Some(keys),
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Exec
    let records = reload(&rig, session_id).await?;

    // -- Check
    assert!(
        matches!(records.first(), Some(SessionRecord::Prompt(prompt)) if prompt.text == TRIGGER),
        "a kind-less turn keeps its prompt row: {records:?}"
    );
    assert!(
        !records
            .iter()
            .any(|record| matches!(record, SessionRecord::A2aTask(_))),
        "no record, no record row"
    );
    Ok(())
}

// region:    --- Test Support

/// A peer task that reached a terminal state, with a long id so the derived
/// line's truncation is part of the round-trip.
fn peer_task() -> Result<A2aTaskRecord> {
    let timestamp = chrono::DateTime::from_timestamp(1_700_000_000, 0).ok_or("valid timestamp")?;
    Ok(A2aTaskRecord {
        task: ExternalTaskRecord {
            id: "afa1fbf3-1111-2222-3333-444444444444".to_string(),
            context_id: Some("ctx-1".to_string()),
            parent_task_id: None,
            status: ExternalTaskStatus {
                state: ExternalTaskState::Rejected,
                timestamp,
                message: None,
            },
            history: None,
            artifacts: Vec::new(),
            created_at: Some(timestamp),
            metadata: None,
        },
        agent_label: "lucy".to_string(),
    })
}

// endregion: --- Test Support

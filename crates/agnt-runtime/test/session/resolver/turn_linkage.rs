//!
//! The reload attribution: the fold numbers every row by the turn boundary the
//! log carries, so a row's position names the turn it was published under, and the
//! store's rows answer the turn each prompt opens.

use super::*;
use crate::session::settle::{FactStore, SettleInput};
use crate::session::{RigStoreConfig, StoreType};

/// Seed `session_id`'s log with `messages` and answer the keys rig gave them.
async fn seed(
    rig: &RigStoreConfig,
    session_id: &str,
    messages: Vec<Message>,
) -> Result<Vec<agnt_storage::MessageKey>> {
    let store = rig.open(session_id).await?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.extend(messages);
    rig_memory::save(&*store, session_id, &mut conversation)?;
    let saved = rig_memory::load(&*store, session_id)?;
    Ok(crate::session::settle::entry_keys(saved.entries()))
}

/// The turn each prompt of `records` opens, counted from the log's boundaries.
fn prompt_turns(records: &[SessionRecord]) -> Vec<i64> {
    let mut turn = 1;
    let mut turns = Vec::new();
    for record in records {
        match record {
            SessionRecord::Turn(_) => turn += 1,
            SessionRecord::Prompt(_) => turns.push(turn),
            _ => {}
        }
    }
    turns
}

/// The reload draws the turns the log places, never the attribution table: a
/// second prompt opens the turn after the one its predecessor closed.
#[tokio::test]
async fn reload_attributes_each_row_to_the_turn_the_log_places_it() -> Result<()> {
    // -- Setup & Fixtures: four entries, only the first two settled under a turn
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-turn-linkage";
    let keys = seed(
        &rig,
        session_id,
        vec![
            Message::user("q1"),
            Message::assistant("a1"),
            Message::user("q2"),
            Message::assistant("a2"),
        ],
    )
    .await?;
    assert_eq!(keys.len(), 4, "four entries, four keys");
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(vec![keys[0], keys[1]]),
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Exec
    let store = rig.open(session_id).await?;
    let records = crate::session::resolver::read_records(&rig, &store, session_id).await?;

    // -- Check: the second prompt opens turn 2 although no turn row holds it
    assert_eq!(
        prompt_turns(&records),
        vec![1, 2],
        "the log's first prompt opens turn 1 and its second opens turn 2: {records:?}"
    );
    Ok(())
}

/// A fold that drops the rows above keeps every remaining row numbered from the
/// first turn the log holds: the number is the log's, and the footer facts ride
/// the rows.
#[tokio::test]
async fn reload_numbers_the_rows_from_the_first_turn_the_log_keeps() -> Result<()> {
    // -- Setup & Fixtures: two settled turns, then the log folds to the second
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-turn-linkage-fold";
    let keys = seed(
        &rig,
        session_id,
        vec![Message::user("q1"), Message::assistant("a1")],
    )
    .await?;
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(keys.clone()),
            records: &[],
            a2a_task: None,
        })
        .await?;
    let keys = seed(
        &rig,
        session_id,
        vec![Message::user("q2"), Message::assistant("a2")],
    )
    .await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_900_000,
            keys: Some(keys[2..].to_vec()),
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Exec: the log now holds only the later pair, and the sweep's write folds
    // it again
    let store = rig.open(session_id).await?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.splice(0..2, Vec::new(), rig_memory::summary_author());
    rig_memory::save(&*store, session_id, &mut conversation)?;
    facts.record_transcript(session_id).await;
    let records = crate::session::resolver::read_records(&rig, &store, session_id).await?;

    // -- Check: the two remaining entries are the log's first turn now, and the
    // turn numbers are the fold's own.
    assert_eq!(
        prompt_turns(&records),
        vec![1],
        "a swept head renumbers the transcript from the first turn it keeps: {records:?}"
    );
    Ok(())
}

//!
//! The store's transcript rows are the settle's write: a settled turn folds the
//! session's conversation into the rows a reload reads back, and the reload writes
//! nothing of its own.

use super::*;

use crate::hook::TurnToolRecord;
use crate::session::RigStoreConfig;
use crate::session::StoreType;
use crate::session::resolver::{DefaultSessionResolver, SessionResolutionInput, SessionResolver};
use crate::session::settle::{FactStore, SettleInput};
use agnt_storage::{
    MessageKey, RigAdapter, ToolCallStatus, TranscriptRecord, TranscriptRow, TranscriptStamp,
};

/// The fold a session's conversation produces and the rows the settle writes are
/// one transcript: a settled session with user text, an answer and a settled call
/// reads back one row per block, in fold order, with the facts each row can
/// carry.
#[tokio::test]
async fn settle_records_the_fold_as_the_session_transcript() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let cwd = std::path::PathBuf::from("/home/user/project");
    let session_id = format!("{}-shadow-write", crate::session::prefix::dir_prefix(&cwd));
    let call = "call-1";
    let keys = seed(&rig, &session_id, answered_turn()?).await?;
    let records = [TurnToolRecord {
        call_id: CallId::from_wire(call),
        name: ToolName::new("read_file")?,
        arguments: "{\"path\":\"/tmp/test.txt\"}".to_string(),
        result: Some("the file's text".to_string()),
        success: Some(true),
        error_kind: None,
        status: Some(ToolStatus::Success),
        gate: None,
    }];
    FactStore::open(&rig)
        .await?
        .settle(SettleInput {
            session_id: &session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(keys[..2].to_vec()),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Exec: the settle wrote the rows, and the attach that follows hydrates the
    // session through them.
    let resolved = DefaultSessionResolver::new(rig.clone())
        .resolve(SessionResolutionInput {
            resolves_session: true,
            session_id: Some("shadow-write".to_string()),
            cwd,
        })
        .await?;
    let read = RigAdapter::new(rig.facts_blocking()?, &session_id).transcript()?;

    // -- Check
    assert!(
        resolved.should_hydrate_transcript,
        "the attach SHALL hydrate the session it reads"
    );
    let expected = vec![
        TranscriptRecord::new(
            &session_id,
            0,
            TranscriptRow::User {
                content: "q1".to_string(),
                stamp: Some(TranscriptStamp {
                    millis: 1_790_974_800_000,
                    model: Some("anthropic/claude-sonnet-4-5".to_string()),
                    agent: Some("tester".to_string()),
                }),
            },
        )
        .with_turn_seq(Some(1)),
        TranscriptRecord::new(
            &session_id,
            1,
            TranscriptRow::Assistant {
                content: "a1".to_string(),
            },
        )
        .with_turn_seq(Some(1)),
        TranscriptRecord::new(
            &session_id,
            2,
            TranscriptRow::Tool {
                // The call's identity is the kernel's: its key is derived from the
                // name and the arguments, so the row and a replay name one call.
                call_id: "read_file\n{\"path\":\"/tmp/test.txt\"}".to_string(),
                name: "read_file".to_string(),
                executed_name: Some("read_file".to_string()),
                arguments: Some("{\"path\":\"/tmp/test.txt\"}".to_string()),
                result: Some("the file's text".to_string()),
                success: Some(true),
                status: Some(ToolCallStatus::Success),
                error_kind: None,
            },
        )
        .with_turn_seq(Some(1)),
    ];
    assert_eq!(
        read, expected,
        "the fold's rows SHALL read back in fold order"
    );
    Ok(())
}

/// A store that holds no rows still answers the session's transcript: the decoded
/// log draws it. The reload writes nothing, so a store no settle has written keeps
/// answering the same way.
#[tokio::test]
async fn reload_without_store_rows_still_draws_the_transcript() -> Result<()> {
    // -- Setup & Fixtures: a seeded log no settle has recorded
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let cwd = std::path::PathBuf::from("/home/user/project");
    let session_id = format!("{}-no-rows", crate::session::prefix::dir_prefix(&cwd));
    seed(&rig, &session_id, answered_turn()?).await?;
    let before = RigAdapter::new(rig.facts_blocking()?, &session_id).transcript()?;

    // -- Exec: the attach reads the session while the store holds no row
    let resolved = DefaultSessionResolver::new(rig.clone())
        .resolve(SessionResolutionInput {
            resolves_session: true,
            session_id: Some("no-rows".to_string()),
            cwd,
        })
        .await?;

    // -- Check: the empty store draws the whole transcript, and the reload that
    // read it wrote nothing
    assert!(
        before.is_empty(),
        "the fixture's store SHALL hold no transcript row yet"
    );
    assert_eq!(
        row_kinds(&resolved.initial_records),
        vec!["user", "assistant", "tool"],
        "a store with no rows SHALL still answer the session's transcript"
    );
    assert!(
        RigAdapter::new(rig.facts_blocking()?, &session_id)
            .transcript()?
            .is_empty(),
        "the reload SHALL NOT record the rows it decoded"
    );
    Ok(())
}

/// Two settled turns write one transcript, and the second's rows land after the
/// first's: each position holds the row its turn folded, and a row written before
/// keeps its position.
#[tokio::test]
async fn two_settles_record_one_transcript() -> Result<()> {
    // -- Setup & Fixtures: one settled turn, then a second one's entries
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let cwd = std::path::PathBuf::from("/home/user/project");
    let session_id = format!("{}-shadow-twice", crate::session::prefix::dir_prefix(&cwd));
    let first = seed(&rig, &session_id, answered_turn()?).await?;
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id: &session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(first[..2].to_vec()),
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Exec: a later turn appends to the conversation, and settles
    let saved = seed(
        &rig,
        &session_id,
        vec![Message::user("q2"), Message::assistant("a2")],
    )
    .await?;
    facts
        .settle(SettleInput {
            session_id: &session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_900_000,
            keys: Some(saved[first.len()..].to_vec()),
            records: &[],
            a2a_task: None,
        })
        .await?;
    let read = RigAdapter::new(rig.facts_blocking()?, &session_id).transcript()?;

    // -- Check: each turn's blocks land at their own positions, in fold order
    assert_eq!(read.len(), 5, "each turn holds its own rows: {read:?}");
    assert_eq!(read[0].row_seq(), 0);
    assert_eq!(read[4].row_seq(), 4);
    let turns: Vec<Option<i64>> = read.iter().map(|record| record.turn_seq()).collect();
    assert_eq!(
        turns,
        vec![Some(1), Some(1), Some(1), Some(2), Some(2)],
        "the rows SHALL carry the turn their block was published under"
    );
    Ok(())
}

// region:    --- Support

/// One turn the model answered with text beside one call, and the call's result.
fn answered_turn() -> Result<Vec<Message>> {
    let name = ToolName::new("read_file")?;
    Ok(vec![
        Message::user("q1"),
        Message::Assistant(AssistantMessage::new(vec![
            AssistantContent::Text(Text::new("a1")),
            AssistantContent::ToolCall(ToolCall::new(
                CallId::from_wire("call-1"),
                ToolFunction::new(name.clone(), json!({"path": "/tmp/test.txt"})),
            )),
        ])),
        Message::User {
            content: vec![UserContent::ToolResult(ToolResult {
                call: CallId::from_wire("call-1"),
                name,
                content: vec![ToolResultContent::Text(Text::new("the file's text"))],
                is_error: false,
            })],
        },
    ])
}

/// Append `messages` to the log of `session_id`, and answer rig's key for each
/// entry the log holds.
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

// endregion: --- Support

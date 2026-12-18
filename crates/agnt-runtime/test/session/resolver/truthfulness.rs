//!
//! The truthfulness oracle: the transcript a reload hydrates through the store's
//! rows is the transcript the live fold produces from the same log — block for
//! block, stamp for stamp, status for status.

use super::*;
use crate::hook::TurnToolRecord;
use crate::session::RigStoreConfig;
use crate::session::StoreType;
use crate::session::resolver::{DefaultSessionResolver, SessionResolutionInput, SessionResolver};
use crate::session::settle::{FactStore, SettleInput};
use crate::types::{Image, Opaque};
use agnt_storage::{MessageKey, RigAdapter, TranscriptRow};

/// The summary rig-memory splices into the log when a compaction sweeps.
const SUMMARY: &str = "The conversation before this point was compacted into this summary:\n\n\
<summary>\nrolled up\n</summary>";

/// WHEN a session's log carries every block kind, THE re-hydration read SHALL
/// produce the record log the live fold produces from the same log.
async fn live_transcript(rig: &RigStoreConfig, session_id: &str) -> Result<Vec<SessionRecord>> {
    let facts = FactStore::open(rig).await?.read(session_id).await?;
    let store = rig.open(session_id).await?;
    let conversation = rig_memory::load(&*store, session_id)?;
    let turns = facts.entry_turns();
    let entries: Vec<StoredEntry> = conversation
        .entries()
        .map(|entry| {
            let key = crate::session::settle::entry_keys([entry]);
            StoredEntry {
                message: entry.message.clone(),
                author: entry.author.cloned(),
                turn_seq: key.first().and_then(|key| turns.get(key)).copied(),
            }
        })
        .collect();
    Ok(crate::session::resolver::hydrate_transcript_records(
        &entries,
        &facts.status_map(),
        &facts.error_kind_map(),
        &facts.turns,
        &facts.completion_records(),
        &facts.gates,
    ))
}

#[tokio::test]
async fn attach_hydrates_the_transcript_the_live_fold_produces() -> Result<()> {
    // -- Setup & Fixtures: a log carrying every block kind the record keeps
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let cwd = std::path::PathBuf::from("/home/user/project");
    let session_id = format!("{}-truth", crate::session::prefix::dir_prefix(&cwd));
    let keys = seed(&rig, &session_id).await?;
    let records = [
        TurnToolRecord {
            call_id: CallId::from_wire("call-2"),
            name: ToolName::new("nu")?,
            arguments: "{\"command\":\"ls\"}".to_string(),
            result: None,
            success: None,
            error_kind: None,
            status: Some(ToolStatus::Cancelled),
            gate: None,
        },
        // A classified failure: the row the fold writes keeps the kind, so the
        // reloaded record is the one the live decode carries.
        TurnToolRecord {
            call_id: CallId::from_wire("call-3"),
            name: ToolName::new("nu")?,
            arguments: "{\"command\":\"ping\"}".to_string(),
            result: Some("it timed out".to_string()),
            success: Some(false),
            error_kind: Some("timeout".to_string()),
            status: Some(ToolStatus::Failed),
            gate: None,
        },
    ];
    FactStore::open(&rig)
        .await?
        .settle(SettleInput {
            session_id: &session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(keys),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Exec: the attach reads the rows the settle wrote, and hydrates the
    // session through them
    let resolver = DefaultSessionResolver::new(rig.clone());
    let input = || SessionResolutionInput {
        resolves_session: true,
        session_id: Some("truth".to_string()),
        cwd: cwd.clone(),
    };
    let seeded = resolver.resolve(input()).await?;
    let rows = RigAdapter::new(rig.facts_blocking()?, &session_id).transcript()?;
    let resolved = resolver.resolve(input()).await?;
    let expected = live_transcript(&rig, &session_id).await?;

    // -- Check: the two logs are one, and the record holds every carrier
    assert!(
        seeded.should_hydrate_transcript,
        "the attach SHALL hydrate the session it reads"
    );
    assert!(
        !rows.is_empty(),
        "the settle SHALL record the session's rows, so the attaches read them"
    );
    assert!(
        resolved.should_hydrate_transcript,
        "the store's rows SHALL hydrate the session they hold"
    );
    let (hydrated, expected) = shared_inference_ids(&resolved.initial_records, &expected);
    assert_eq!(
        hydrated, expected,
        "the store's rows SHALL hydrate the record log the live fold produces"
    );
    let kinds = ["user", "assistant", "tool", "compaction", "reasoning"];
    for kind in kinds {
        assert!(
            rows.iter().any(|record| kind_of(record.row()) == kind),
            "the record SHALL keep every {kind} block: {rows:?}"
        );
    }
    Ok(())
}

// region:    --- Support

/// The kind token of `row`.
fn kind_of(row: &TranscriptRow) -> &'static str {
    match row {
        TranscriptRow::User { .. } => "user",
        TranscriptRow::Assistant { .. } => "assistant",
        TranscriptRow::System { .. } => "system",
        TranscriptRow::Tool { .. } => "tool",
        TranscriptRow::Compaction { .. } => "compaction",
        TranscriptRow::Reasoning { .. } => "reasoning",
    }
}

/// Seed `session_id`'s log with every block kind, each answered where it asks,
/// and answer the keys rig gave the entries.
async fn seed(rig: &RigStoreConfig, session_id: &str) -> Result<Vec<MessageKey>> {
    let store = rig.open(session_id).await?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.extend(vec![
        Message::user("q1"),
        Message::Assistant(AssistantMessage::new(vec![
            AssistantContent::Text(Text::new("a1")),
            AssistantContent::ToolCall(ToolCall::new(
                CallId::from_wire("call-1"),
                ToolFunction::new(
                    ToolName::new("read_file")?,
                    json!({"path": "/tmp/test.txt"}),
                ),
            )),
            AssistantContent::Text(Text::new("")),
        ])),
        Message::User {
            content: vec![UserContent::ToolResult(ToolResult {
                call: CallId::from_wire("call-1"),
                name: ToolName::new("read_file")?,
                content: vec![ToolResultContent::Text(Text::new("the file's text"))],
                is_error: false,
            })],
        },
        Message::Assistant(AssistantMessage::new(vec![
            AssistantContent::Reasoning(rig::completion::message::Reasoning::new("thinking")),
            AssistantContent::ToolCall(ToolCall::new(
                CallId::from_wire("call-2"),
                ToolFunction::new(ToolName::new("nu")?, json!({"command": "ls"})),
            )),
            AssistantContent::Image(Image {
                data: crate::types::DocumentSourceKind::Base64("iVBORw0KGgo=".to_string()),
                ..Image::default()
            }),
            AssistantContent::Opaque(Opaque {
                item: json!({"type": "server_tool_use"}),
                replay: true,
            }),
            AssistantContent::ToolCall(ToolCall::new(
                CallId::from_wire("call-3"),
                ToolFunction::new(ToolName::new("nu")?, json!({"command": "ping"})),
            )),
        ])),
        Message::User {
            content: vec![UserContent::ToolResult(ToolResult {
                call: CallId::from_wire("call-3"),
                name: ToolName::new("nu")?,
                content: vec![ToolResultContent::Text(Text::new("it timed out"))],
                is_error: true,
            })],
        },
        Message::user("q2"),
        Message::System {
            content: "a system note".to_string(),
        },
    ]);
    // The compaction's summary is an entry the store authored, not the user's.
    conversation.push(
        rig::conversation::Entry::new(Message::user(SUMMARY)).by(rig_memory::summary_author()),
    );
    rig_memory::save(&*store, session_id, &mut conversation)?;
    let saved = rig_memory::load(&*store, session_id)?;
    Ok(crate::session::settle::entry_keys(saved.entries()))
}

// endregion: --- Support

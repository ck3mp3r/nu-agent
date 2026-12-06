//!
//! The reload's failure record: the classification the store kept rides the
//! snapshot row, and the projection rebuilds the outcome the live settle built.

use super::*;

use crate::hook::TurnToolRecord;
use crate::protocol::contracts::project_snapshots;
use crate::session::RigStoreConfig;
use crate::session::StoreType;
use crate::session::settle::{FactStore, SettleInput};
use agnt_kernel::{ErrorRecord, SessionRecord, ToolErrorKind, ToolOutcome, ToolRecord};
use agnt_storage::{ToolCallStatus, ToolCalls};

/// WHEN a call settles with a failure classification, THE reload SHALL rebuild
/// the same classification on the replayed outcome, with the row's content face
/// as its sentence.
#[tokio::test]
async fn reload_round_trips_the_error_kind_the_settle_recorded() -> Result<()> {
    // -- Setup & Fixtures: one call whose handler classified the failure.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-error-kind-round-trip";
    let call = CallId::from_wire("call-timeout");
    let text = "the command timed out after 120 seconds";
    let records = [TurnToolRecord {
        call_id: call.clone(),
        name: ToolName::new("nu")?,
        arguments: json!({"command": "sleep 200"}).to_string(),
        result: Some(text.to_string()),
        success: Some(false),
        error_kind: Some("timeout".to_string()),
        status: Some(ToolStatus::Failed),
        gate: None,
    }];
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Exec: the reload reads the facts and hydrates the call's row from them.
    let replayed = reload(&facts, session_id, &call, text).await?;

    // -- Check: the rebuilt variant carries the live classification.
    let error = replayed_error(&replayed)?;
    assert_eq!(
        error.kind,
        ToolErrorKind::Timeout,
        "the stored kind replays"
    );
    assert_eq!(
        error.message, text,
        "the row's content face is the sentence the replay states"
    );
    Ok(())
}

/// WHEN a row predates the column, THE reload SHALL leave the classification
/// absent and THE replay SHALL keep today's defaults: the fallback its status
/// names, and no sentence.
#[tokio::test]
async fn reload_of_a_row_written_before_the_column_keeps_the_defaults() -> Result<()> {
    // -- Setup & Fixtures: a call whose settle knew no classification.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-error-kind-absent";
    let call = CallId::from_wire("call-old");
    let text = "read failed: No such file or directory (os error 2)";
    let records = [TurnToolRecord {
        call_id: call.clone(),
        name: ToolName::new("read_file")?,
        arguments: json!({"path": "/tmp/a.txt"}).to_string(),
        result: Some(text.to_string()),
        success: Some(false),
        error_kind: None,
        status: Some(ToolStatus::Failed),
        gate: None,
    }];
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Exec
    let replayed = reload(&facts, session_id, &call, text).await?;

    // -- Check
    let error = replayed_error(&replayed)?;
    assert_eq!(
        error.kind,
        ToolErrorKind::Other,
        "a row with no kind replays the fallback its status names"
    );
    assert_eq!(error.message, "", "a row with no kind replays no sentence");
    Ok(())
}

/// WHEN a stored kind names no variant, THE reload SHALL log and skip it: the
/// call replays as a row that recorded none, and its neighbours still answer.
#[tokio::test]
async fn reload_skips_a_stored_kind_that_names_no_variant() -> Result<()> {
    // -- Setup & Fixtures: a turn, then two call rows — one readable, one not.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let session_id = "test-error-kind-unknown";
    let facts = FactStore::open(&rig).await?;
    facts
        .settle(SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &[],
            a2a_task: None,
        })
        .await?;
    let calls = ToolCalls::new(rig.facts_blocking()?);
    for (call, kind) in [("call-known", "timeout"), ("call-unknown", "no_such_kind")] {
        calls
            .record(agnt_storage::CallFact {
                session_id: session_id.to_string(),
                call: call.to_string(),
                turn_seq: 1,
                status: ToolCallStatus::Failed,
                error_kind: Some(kind.to_string()),
                settled_millis: 1_790_974_800_000,
            })
            .await?;
    }

    // -- Exec
    let read = facts.read(session_id).await?;
    let kinds = read.error_kind_map();

    // -- Check
    assert_eq!(
        kinds.get("call-known"),
        Some(&ToolErrorKind::Timeout),
        "the readable kind answers: {kinds:?}"
    );
    assert!(
        !kinds.contains_key("call-unknown"),
        "a kind that names no variant is skipped: {kinds:?}"
    );
    Ok(())
}

// region:    --- Support

/// The record log a reload of `session_id` projects, with `call` answered by
/// `text`.
async fn reload(
    facts: &FactStore,
    session_id: &str,
    call: &CallId,
    text: &str,
) -> Result<Vec<SessionRecord>> {
    let read = facts.read(session_id).await?;
    let entries = call_entries(call, text)?;
    let snapshots = crate::session::resolver::hydrate_transcript_messages(
        &entries,
        std::path::Path::new("/tmp"),
        &read.status_map(),
        &read.error_kind_map(),
        &read.turns,
        &read.completion_records(),
        &read.gates,
    );
    Ok(project_snapshots(snapshots).0)
}

/// The entries one answered call folds to: the call and its result.
fn call_entries(call: &CallId, text: &str) -> Result<Vec<StoredEntry>> {
    let name = ToolName::new("nu")?;
    Ok(vec![
        StoredEntry {
            message: Message::Assistant(AssistantMessage::new(vec![AssistantContent::ToolCall(
                ToolCall::new(
                    call.clone(),
                    ToolFunction::new(name.clone(), json!({"command": "sleep 200"})),
                ),
            )])),
            author: None,
            turn_seq: Some(1),
        },
        StoredEntry {
            message: Message::User {
                content: vec![UserContent::ToolResult(ToolResult {
                    call: call.clone(),
                    name,
                    content: vec![ToolResultContent::Text(Text::new(text))],
                    is_error: true,
                })],
            },
            author: None,
            turn_seq: Some(1),
        },
    ])
}

/// The failure record the replayed call carries.
fn replayed_error(records: &[SessionRecord]) -> Result<ErrorRecord> {
    let outcome: &ToolOutcome = records
        .iter()
        .find_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Completed { outcome, .. }) => Some(outcome),
            _ => None,
        })
        .ok_or("the replay must complete the call")?;
    outcome
        .error()
        .cloned()
        .ok_or_else(|| "the replayed call must carry its failure record".into())
}

// endregion: --- Support

//!
//! The settle's key computation: a turn whose pre-turn log could not be read
//! records nothing, and never repoints the session's history.

use crate::hook::TurnToolRecord;
use crate::session::settle::{FactStore, SettleInput, a2a_task_from_payload, entry_keys, new_keys};
use crate::session::tool_status::ToolStatus;
use crate::session::{RigStoreConfig, StoreType};
use crate::types::{CallId, ToolName};
use agnt_kernel::{PermissionRecord, RequestId};
use agnt_storage::{CallGates, Entries, MessageKey, ToolCalls, Turns};

pub(crate) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const SESSION: &str = "test-settle-keys";

/// The fact tables of a fresh file store in `dir`.
fn facts_config(dir: &std::path::Path) -> RigStoreConfig {
    RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(dir)
}

/// The keys a settled turn records: `k0` and `k1` of turn 1.
fn two_keys() -> [MessageKey; 2] {
    [
        MessageKey {
            made: 1_790_974_800_213,
            id: 0,
        },
        MessageKey {
            made: 1_790_974_800_214,
            id: 1,
        },
    ]
}

/// A turn whose pre-turn log could not be read records nothing, and the first
/// turn's own keys stay on it: history is never repointed.
#[tokio::test]
async fn settle_skips_the_unit_when_the_pre_turn_keys_are_unknown() -> Result<()> {
    // -- Setup & Fixtures: turn 1 settled with the first two keys
    let temp_dir = tempfile::tempdir()?;
    let rig = facts_config(temp_dir.path());
    let facts = FactStore::open(&rig).await?;
    let keys = two_keys();
    facts
        .settle(SettleInput {
            session_id: SESSION,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(keys.to_vec()),
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Exec: turn 2 with the pre-turn keys unknown. Its saved log is the whole
    // session, so passing them as a delta would claim turn 1's entries.
    facts
        .settle(SettleInput {
            session_id: SESSION,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_900_000,
            keys: None,
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Check: no second turn, and every key still points at turn 1
    let turns = Turns::new(rig.facts_blocking()?).read(SESSION).await?;
    assert_eq!(turns.len(), 1, "the unknown turn wrote no row: {turns:?}");
    assert_eq!(turns[0].turn_seq, 1);
    let entries = Entries::new(rig.facts_blocking()?).read(SESSION).await?;
    assert_eq!(entries.len(), keys.len(), "no key of history was repointed");
    assert!(
        entries.iter().all(|entry| entry.turn_seq == 1),
        "every key keeps its own turn: {entries:?}"
    );
    let calls = ToolCalls::new(rig.facts_blocking()?).read(SESSION).await?;
    assert!(calls.is_empty(), "no call row of a skipped turn: {calls:?}");
    Ok(())
}

/// WHEN a dispatch's payload slot carries a completion record, THE runtime SHALL
/// recover it typed; a payload that is no record is no record.
#[test]
fn a2a_task_from_payload_recovers_the_record_it_carries() -> Result<()> {
    // -- Setup & Fixtures: the dispatcher's serialization of a peer completion
    let record = agnt_kernel::A2aTaskRecord {
        task: agnt_kernel::ExternalTaskRecord {
            id: "task-7".to_string(),
            context_id: Some("ctx-42".to_string()),
            parent_task_id: None,
            status: agnt_kernel::ExternalTaskStatus {
                state: agnt_kernel::ExternalTaskState::Completed,
                timestamp: chrono::DateTime::from_timestamp(1_700_000_000, 0)
                    .ok_or("the fixture's instant should be valid")?,
                message: None,
            },
            history: None,
            artifacts: vec![],
            created_at: None,
            metadata: None,
        },
        agent_label: "peer".to_string(),
    };
    let payload = serde_json::to_string(&record)?;

    // -- Exec
    let recovered = a2a_task_from_payload(Some(&payload));
    let absent = a2a_task_from_payload(None);
    let prompt = a2a_task_from_payload(Some("[A2A] Task task-7 by peer: COMPLETED."));

    // -- Check
    assert_eq!(
        recovered,
        Some(record),
        "the payload is the record it carried"
    );
    assert_eq!(absent, None, "no payload is no record");
    assert_eq!(prompt, None, "a prompt that is no record is no record");
    Ok(())
}

/// A turn whose records carry gate narration writes one gate row per gated
/// call, with the rendered preview stripped; a turn whose records carry none
/// writes none.
#[tokio::test]
async fn settle_writes_the_gate_facts_its_records_carry() -> Result<()> {
    // -- Setup & Fixtures: one gated call and one call that narrated no card.
    let temp_dir = tempfile::tempdir()?;
    let rig = facts_config(temp_dir.path());
    let facts = FactStore::open(&rig).await?;
    let call = CallId::from_wire("call-gated");
    let quiet = CallId::from_wire("call-quiet");
    let records = [
        TurnToolRecord {
            call_id: call.clone(),
            name: ToolName::new("nu")?,
            arguments: r#"{"command":"ls"}"#.to_string(),
            result: None,
            success: None,
            error_kind: None,
            status: Some(ToolStatus::Success),
            gate: Some(PermissionRecord::Requested {
                request_id: RequestId::from_minted("perm-0000000000000001"),
                call: agnt_kernel::ToolCall::new(
                    "nu",
                    agnt_kernel::ToolSource::Builtin,
                    r#"{"command":"ls"}"#,
                ),
                rule_identity: "tool:nu".to_string(),
                scope: "tool".to_string(),
                pattern: "nu".to_string(),
                target_field: None,
                mode: Some("ask".to_string()),
                summary: "ls".to_string(),
                shows_preview: true,
                preview: Some("ls".to_string()),
            }),
        },
        TurnToolRecord {
            call_id: quiet,
            name: ToolName::new("read_file")?,
            arguments: r#"{"path":"/tmp/a.txt"}"#.to_string(),
            result: Some("a.txt".to_string()),
            success: Some(true),
            error_kind: None,
            status: Some(ToolStatus::Success),
            gate: None,
        },
    ];

    // -- Exec
    facts
        .settle(SettleInput {
            session_id: SESSION,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Check: one gate row, its record stripped of the rendered preview.
    let gates = CallGates::new(rig.facts_blocking()?).read(SESSION).await?;
    let [gate] = gates.as_slice() else {
        return Err(format!("one gated call writes one row: {gates:?}").into());
    };
    assert_eq!(gate.call, call.to_string());
    assert!(
        gate.record.contains(r#""preview":null"#),
        "the rendered preview is stripped at write time: {}",
        gate.record
    );
    let PermissionRecord::Requested {
        summary,
        shows_preview,
        preview,
        ..
    } = serde_json::from_str::<PermissionRecord>(&gate.record)?
    else {
        return Err(format!("the stored record is the narration: {}", gate.record).into());
    };
    assert_eq!(summary, "ls", "the facts survive the round trip");
    assert!(shows_preview, "the card flag survives the round trip");
    assert_eq!(preview, None, "the content is never stored");

    // -- Check: the read exposes the facts by call id.
    let read = facts.read(SESSION).await?;
    assert!(
        matches!(
            read.gates.get(&call.to_string()),
            Some(PermissionRecord::Requested { .. })
        ),
        "the gate map answers the call's facts: {:?}",
        read.gates
    );
    assert!(
        read.gates.len() == 1,
        "a call with no narration has no entry: {:?}",
        read.gates
    );
    Ok(())
}

/// A stored gate row whose record text no longer parses is skipped: the reload
/// answers the session's other facts and draws the unreadable call with no card.
#[tokio::test]
async fn settle_read_skips_a_gate_row_whose_record_does_not_parse() -> Result<()> {
    // -- Setup & Fixtures: one readable row and one garbage row.
    let temp_dir = tempfile::tempdir()?;
    let rig = facts_config(temp_dir.path());
    let facts = FactStore::open(&rig).await?;
    let good = CallId::from_wire("call-good");
    let garbage = CallId::from_wire("call-garbage");
    let records = [TurnToolRecord {
        call_id: good.clone(),
        name: ToolName::new("nu")?,
        arguments: r#"{"command":"ls"}"#.to_string(),
        result: None,
        success: None,
        error_kind: None,
        status: Some(ToolStatus::Success),
        gate: Some(PermissionRecord::Requested {
            request_id: RequestId::from_minted("perm-0000000000000002"),
            call: agnt_kernel::ToolCall::new(
                "nu",
                agnt_kernel::ToolSource::Builtin,
                r#"{"command":"ls"}"#,
            ),
            rule_identity: "tool:nu".to_string(),
            scope: "tool".to_string(),
            pattern: "nu".to_string(),
            target_field: None,
            mode: Some("ask".to_string()),
            summary: "ls".to_string(),
            shows_preview: true,
            preview: Some("ls".to_string()),
        }),
    }];
    facts
        .settle(SettleInput {
            session_id: SESSION,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &records,
            a2a_task: None,
        })
        .await?;
    // -- Setup: a row a newer producer would not have written.
    CallGates::new(rig.facts_blocking()?)
        .record(agnt_storage::CallGateFact {
            session_id: SESSION.to_string(),
            call: garbage.to_string(),
            turn_seq: 1,
            record: "{ this is not a record".to_string(),
            gated_millis: 1_790_974_800_000,
        })
        .await?;

    // -- Exec
    let read = facts.read(SESSION).await?;

    // -- Check: the unreadable row is skipped, and the readable one still answers.
    assert!(
        !read.gates.contains_key(&garbage.to_string()),
        "the unparseable row is skipped: {:?}",
        read.gates
    );
    assert!(
        matches!(
            read.gates.get(&good.to_string()),
            Some(PermissionRecord::Requested { .. })
        ),
        "the other facts still answer: {:?}",
        read.gates
    );
    Ok(())
}

/// A turn whose records carry no gate narration writes none.
#[tokio::test]
async fn settle_writes_no_gate_rows_without_gate_narration() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = tempfile::tempdir()?;
    let rig = facts_config(temp_dir.path());
    let facts = FactStore::open(&rig).await?;
    let records = [TurnToolRecord {
        call_id: CallId::from_wire("call-plain"),
        name: ToolName::new("read_file")?,
        arguments: r#"{"path":"/tmp/a.txt"}"#.to_string(),
        result: Some("a.txt".to_string()),
        success: Some(true),
        error_kind: None,
        status: Some(ToolStatus::Success),
        gate: None,
    }];

    // -- Exec
    facts
        .settle(SettleInput {
            session_id: SESSION,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(Vec::new()),
            records: &records,
            a2a_task: None,
        })
        .await?;

    // -- Check
    assert!(
        CallGates::new(rig.facts_blocking()?)
            .read(SESSION)
            .await?
            .is_empty(),
        "a turn that narrated no card writes no gate row"
    );
    Ok(())
}

/// The delta is named only when the "before" is known; an empty known log is a
/// real first turn and settles every saved key.
#[test]
fn new_keys_names_the_delta_only_when_the_before_is_known() {
    // -- Setup & Fixtures
    let keys = two_keys();
    let saved = keys.to_vec();

    // -- Exec & Check
    assert_eq!(
        new_keys(&saved, None),
        None,
        "an unread before yields no delta, not the whole log"
    );
    assert_eq!(
        new_keys(&saved, Some(&[])),
        Some(keys.to_vec()),
        "the first turn's empty log is a known before"
    );
    assert_eq!(
        new_keys(&saved, Some(&keys[..1])),
        Some(vec![keys[1]]),
        "only the keys beyond the known before"
    );
}

/// WHEN the turn's own compaction spliced the log mid-turn, THE settle's key
/// subtraction SHALL still name only the turn's own entries: a splice removes
/// keys and adds one, so the pre-turn keys stay the right "before" and the
/// summary it wrote is the turn's own entry.
#[test]
fn new_keys_after_a_turn_splice_names_the_summary_not_the_replaced_entries() -> Result<()> {
    // -- Setup & Fixtures: a pre-turn log of three entries.
    let store = rig_memory::MemoryStore::default();
    let mut conversation = rig_memory::load(&store, SESSION)?;
    conversation.extend([
        crate::types::Message::user("q1"),
        crate::types::Message::assistant("a1"),
        crate::types::Message::user("q2"),
    ]);
    rig_memory::save(&store, SESSION, &mut conversation)?;
    let before = entry_keys(rig_memory::load(&store, SESSION)?.entries());

    // -- Exec: the turn's own splice replaces the first two entries, and its
    // recovery write adds one row after the summary.
    let mut conversation = rig_memory::load(&store, SESSION)?;
    let replaces = conversation
        .messages()
        .get(..2)
        .unwrap_or_default()
        .to_vec();
    let state = rig_memory::SummaryState {
        summary: "the older turns, summarized".to_string(),
        ..Default::default()
    };
    rig_memory::apply_summary(&mut conversation, &replaces, &state)
        .ok_or("the splice reads the entries it replaces")?;
    conversation.extend([crate::types::Message::assistant("the turn's own answer")]);
    rig_memory::save(&store, SESSION, &mut conversation)?;
    let stored = rig_memory::load(&store, SESSION)?;
    let saved = entry_keys(stored.entries());
    let named = new_keys(&saved, Some(&before)).ok_or("the pre-turn keys are known")?;

    // -- Check: the summary the splice wrote and the turn's own row are named.
    let first = stored
        .entries()
        .next()
        .ok_or("the spliced log is non-empty")?;
    assert_eq!(
        named.first().map(|key| key.id),
        Some(first.id.get() as i64),
        "the summary the turn's splice wrote is the turn's first entry: {named:?}"
    );
    assert_eq!(
        named.len(),
        2,
        "the summary and the turn's own row are the whole delta: {named:?}"
    );
    assert!(
        !named.iter().any(|key| before.contains(key)),
        "a kept pre-turn entry is never claimed by the turn: {named:?}"
    );
    Ok(())
}

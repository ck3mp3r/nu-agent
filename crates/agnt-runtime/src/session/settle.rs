//! The turn's settle: the turn row, the entry keys and the call rows.
//!
//! One settled turn is one transaction. The facts the turn recorded and rig's
//! key for each entry it persisted travel together, so a reload reads a turn
//! and the entries it holds, or neither. The ordinal is the count of the
//! session's settled turns: this module assigns it, the services receive it.

// region:    --- Modules

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use agnt_storage::{
    A2aTaskFact, A2aTasks, CallFact, CallGateFact, CallGates, Entries, EntryTurn, MessageKey,
    Settle, SettleRecord, Storage, ToolCallStatus, ToolCalls, TurnFacts, Turns,
};

use super::MemoryError;
use super::blocking::on_pool;
use super::factory::RigStoreConfig;
use super::tool_status::{ToolErrorKindMap, ToolStatus, ToolStatusMap};
use crate::hook::TurnToolRecord;
use agnt_kernel::{A2aTaskRecord, PermissionRecord, ToolErrorKind};

// endregion:    --- Modules

// region:    --- Types

/// What one finished turn records, as the settle path hands it over.
#[derive(Debug)]
pub struct SettleInput<'a> {
    /// The session the turn belongs to.
    pub session_id: &'a str,
    /// The model identity the turn ran under, `vendor/model`.
    pub model: &'a str,
    /// The persona that answered the turn, empty when none was loaded.
    pub agent: &'a str,
    /// When the turn was submitted, in milliseconds since the Unix epoch.
    pub submitted_millis: i64,
    /// rig's key for each entry the turn persisted, `None` when the pre-turn
    /// log could not be read.
    ///
    /// The keys are a difference against what the log held when the turn
    /// started. When that read fails there is nothing to subtract: an empty
    /// "before" would name the session's whole history as this turn's entries.
    pub keys: Option<Vec<MessageKey>>,
    /// Every call the turn dispatched, in dispatch order. A call that gated
    /// carries the permission facts it narrated; the settle writes them beside
    /// the turn, with the rendered preview stripped.
    pub records: &'a [TurnToolRecord],
    /// The A2A completion record the turn carried, when the turn answered a
    /// remote task. The record rides the turn's settle, so a reload reads it
    /// with the turn it belongs to.
    pub a2a_task: Option<A2aTaskRecord>,
}

/// The facts one session holds, as a reload reads them.
#[derive(Debug, Default)]
pub struct SessionFacts {
    /// The entry attributions, by rig key.
    pub entries: Vec<EntryTurn>,
    /// The statuses the session's calls settled with.
    pub calls: Vec<CallFact>,
    /// The gate narration each of the session's calls carries, by call id, typed:
    /// a stored record that no longer parses is logged and skipped when read.
    pub gates: HashMap<String, PermissionRecord>,
    /// The session's settled turns, in turn order: the recorded submit instant
    /// and the identities each turn ran under.
    pub turns: Vec<TurnFacts>,
    /// The A2A completion record each of the session's turns carried.
    pub a2a_tasks: Vec<A2aTaskFact>,
}

impl SessionFacts {
    /// The status each of the session's calls settled with, by call id.
    pub fn status_map(&self) -> ToolStatusMap {
        self.calls
            .iter()
            .map(|call| (call.call.clone(), tool_status(call.status)))
            .collect()
    }

    /// The failure classification each of the session's calls settled with, by
    /// call id.
    ///
    /// A recorded name that no longer names a variant is logged and skipped: the
    /// replay derives the fallback its status names. A call whose settle stated
    /// no kind, and a row written before the column existed, answers none.
    pub(crate) fn error_kind_map(&self) -> ToolErrorKindMap {
        self.calls
            .iter()
            .filter_map(|call| {
                let stored = call.error_kind.as_deref()?;
                match stored.parse::<ToolErrorKind>() {
                    Ok(kind) => Some((call.call.clone(), kind)),
                    Err(()) => {
                        log::warn!(
                            "Skipping the error kind of call '{}': '{stored}' names no \
                             classification",
                            call.call
                        );
                        None
                    }
                }
            })
            .collect()
    }

    /// The turn each entry was persisted under, by rig key.
    pub fn entry_turns(&self) -> HashMap<MessageKey, i64> {
        self.entries
            .iter()
            .map(|entry| (entry.key, entry.turn_seq))
            .collect()
    }

    /// The A2A completion record each turn carried, by turn. The reload reads it
    /// to join a turn's row to its record; no surface calls it.
    ///
    /// A stored record that no longer parses is logged and skipped: the replay
    /// draws the turn's prompt row instead, never a half-read record.
    pub(crate) fn completion_records(&self) -> HashMap<i64, A2aTaskRecord> {
        self.a2a_tasks
            .iter()
            .filter_map(
                |fact| match serde_json::from_str::<A2aTaskRecord>(&fact.record) {
                    Ok(record) => Some((fact.turn_seq, record)),
                    Err(e) => {
                        log::warn!(
                            "Skipping the A2A completion record of turn {}: {e}",
                            fact.turn_seq
                        );
                        None
                    }
                },
            )
            .collect()
    }
}

/// The fact tables of one database.
pub struct FactStore {
    storage: Arc<Storage>,
}

// endregion:    --- Types

// region:    --- Record Facts

impl TurnToolRecord {
    /// The stored form of the call's gate narration: the call it belongs to, the
    /// turn it gated under, and the record's serialized facts.
    ///
    /// The record is stripped before it is stored — the rendered preview is
    /// dropped, because a replay derives the card again rather than reads it back
    /// — and a record that narrates no card, or does not serialize, is logged and
    /// skipped: the turn settles without it.
    fn gate_fact(
        &self,
        session_id: &str,
        turn_seq: i64,
        gated_millis: i64,
    ) -> Option<CallGateFact> {
        let stored = self.gate.clone()?.stored_form()?;
        match serde_json::to_string(&stored) {
            Ok(text) => Some(CallGateFact {
                session_id: session_id.to_owned(),
                call: self.call_id.to_string(),
                turn_seq,
                record: text,
                gated_millis,
            }),
            Err(e) => {
                log::warn!(
                    "Skipping the gate narration of call '{}' in session '{session_id}': {e}",
                    self.call_id
                );
                None
            }
        }
    }
}

impl SettleInput<'_> {
    /// The stored form of the turn's completion record: the turn it belongs to and
    /// the record's serialized text.
    ///
    /// A record that cannot be serialized is logged and skipped: the turn settles
    /// without it, and the reload draws the turn's prompt row instead.
    fn completion_fact(&self, turn_seq: i64) -> Option<A2aTaskFact> {
        let record = self.a2a_task.as_ref()?;
        let session_id = self.session_id;
        match serde_json::to_string(record) {
            Ok(record) => Some(A2aTaskFact {
                session_id: session_id.to_owned(),
                turn_seq,
                record,
            }),
            Err(e) => {
                log::warn!("Skipping the A2A completion record of session '{session_id}': {e}");
                None
            }
        }
    }
}

// endregion:    --- Record Facts

// region:    --- Constructors

impl FactStore {
    /// The fact tables of `config`'s database.
    ///
    /// The services write through the same SQLite file the session's rig log
    /// lives in. A `Memory` config opens an in-memory database of its own: it
    /// keeps nothing across the store's opens, so neither do its facts.
    ///
    /// # Errors
    ///
    /// [`super::RigStoreError`] when the database cannot be opened.
    pub(crate) async fn open(config: &RigStoreConfig) -> Result<Self, super::RigStoreError> {
        let config = config.clone();
        let storage = on_pool(move || config.facts_blocking())
            .await
            .map_err(super::RigStoreError::from)??;
        Ok(Self { storage })
    }
}

// endregion:    --- Constructors

// region:    --- Operations

impl FactStore {
    /// Records `input` as one settle: the turn row, its entry keys, its calls,
    /// and the store's transcript rows.
    ///
    /// A cancelled turn records nothing: its prompt and its settled calls are
    /// persisted by recovery instead, which settles the turn it closes.
    ///
    /// A turn whose pre-turn log could not be read records nothing either: its
    /// entries are unknown, and attributing the whole log to it would repoint
    /// the session's history. The conversation survives; only this turn's facts
    /// do not land.
    ///
    /// # Errors
    ///
    /// [`MemoryError`] when the facts cannot be read or the unit is refused.
    pub async fn settle(&self, mut input: SettleInput<'_>) -> Result<(), MemoryError> {
        let session_id = input.session_id;
        let Some(keys) = input.keys.take() else {
            log::warn!(
                "Skipping the settle of session '{}': its pre-turn log could not be read, so \
                 the turn's entries are unknown",
                input.session_id
            );
            return Ok(());
        };
        let turns = self.turns(input.session_id).await?;
        let turn_seq = turns
            .iter()
            .map(|turn| turn.turn_seq)
            .max()
            .map_or(1, |max| max + 1);
        let settled_millis = now_millis();
        let calls = input
            .records
            .iter()
            .map(|record| CallFact {
                session_id: input.session_id.to_owned(),
                call: record.call_id.to_string(),
                turn_seq,
                status: call_status(record.status.unwrap_or(ToolStatus::Cancelled)),
                error_kind: record.error_kind.clone(),
                settled_millis,
            })
            .collect();
        let gates = input
            .records
            .iter()
            .filter_map(|record| record.gate_fact(input.session_id, turn_seq, settled_millis))
            .collect();
        let record = SettleRecord {
            turn: TurnFacts {
                session_id: input.session_id.to_owned(),
                turn_seq,
                submitted_millis: input.submitted_millis,
                settled_millis,
                model: input.model.to_owned(),
                agent: input.agent.to_owned(),
            },
            keys,
            calls,
            gates,
            a2a_task: input.completion_fact(turn_seq),
        };
        Settle::new(Arc::clone(&self.storage))
            .record(record)
            .await
            .map_err(MemoryError::backend)?;
        // The conversation holds the turn, so the store's transcript rows are
        // this settle's to write: the fold of the log the conversation decodes
        // to, with the turn that just landed naming every row it bound.
        self.record_transcript(session_id).await;
        Ok(())
    }

    /// Writes `session_id`'s conversation as its transcript rows.
    ///
    /// The facts are read back rather than reused: the rows the fold derives bind
    /// to the turn this settle just landed, and the read is what names it. A
    /// store that cannot answer leaves the rows as they were, and the reload's
    /// decode still draws the transcript.
    pub(crate) async fn record_transcript(&self, session_id: &str) {
        match self.read(session_id).await {
            Ok(facts) => super::transcript::record(&self.storage, session_id, &facts).await,
            Err(error) => log::warn!("Skipping the transcript write of '{session_id}': {error}"),
        }
    }

    /// Everything `session_id` recorded, as a reload reads it.
    ///
    /// # Errors
    ///
    /// [`MemoryError`] when a fact table cannot be read.
    pub async fn read(&self, session_id: &str) -> Result<SessionFacts, MemoryError> {
        let stored = CallGates::new(Arc::clone(&self.storage))
            .read(session_id)
            .await
            .map_err(MemoryError::backend)?;
        Ok(SessionFacts {
            entries: Entries::new(Arc::clone(&self.storage))
                .read(session_id)
                .await
                .map_err(MemoryError::backend)?,
            calls: ToolCalls::new(Arc::clone(&self.storage))
                .read(session_id)
                .await
                .map_err(MemoryError::backend)?,
            gates: gate_map(stored),
            turns: self.turns(session_id).await?,
            a2a_tasks: A2aTasks::new(Arc::clone(&self.storage))
                .read(session_id)
                .await
                .map_err(MemoryError::backend)?,
        })
    }

    /// The agent of the session's most recent recorded turn.
    ///
    /// The most recent turn is the one with the highest `turn_seq`. A session
    /// with no recorded turn answers `None`; a turn that ran persona-less
    /// records the empty string, which is likewise no agent.
    pub async fn last_turn_agent(&self, session_id: &str) -> Result<Option<String>, MemoryError> {
        let last = self
            .turns(session_id)
            .await?
            .into_iter()
            .max_by_key(|turn| turn.turn_seq);
        Ok(last
            .map(|turn| turn.agent)
            .filter(|agent| !agent.trim().is_empty()))
    }

    /// The session's settled turns, in turn order.
    async fn turns(&self, session_id: &str) -> Result<Vec<TurnFacts>, MemoryError> {
        Turns::new(Arc::clone(&self.storage))
            .read(session_id)
            .await
            .map_err(MemoryError::backend)
    }
}

// endregion:    --- Operations

// region:    --- Support

/// The stored gate facts, typed again, by call id.
///
/// A stored record that no longer parses is logged and skipped: the reload
/// draws the call without a card rather than a half-read record.
fn gate_map(stored: Vec<CallGateFact>) -> HashMap<String, PermissionRecord> {
    stored
        .into_iter()
        .filter_map(
            |fact| match serde_json::from_str::<PermissionRecord>(&fact.record) {
                Ok(record) => Some((fact.call, record)),
                Err(e) => {
                    log::warn!("Skipping the gate narration of call '{}': {e}", fact.call);
                    None
                }
            },
        )
        .collect()
}

/// The completion record a dispatch's payload slot carries, parsed once.
///
/// The dispatcher hands the turn its record as serialized data — the same text
/// the model reads — so this is the one place that text becomes typed again.
/// No payload is no record; a payload that is no record is logged and treated
/// as absent, so a turn whose text was never a record settles no record rather
/// than inventing one.
pub(crate) fn a2a_task_from_payload(payload: Option<&str>) -> Option<A2aTaskRecord> {
    match serde_json::from_str::<A2aTaskRecord>(payload?) {
        Ok(record) => Some(record),
        Err(e) => {
            log::warn!("Skipping the turn's A2A payload: {e}");
            None
        }
    }
}

/// The table's status for the turn's structural one.
pub(super) fn call_status(status: ToolStatus) -> ToolCallStatus {
    match status {
        ToolStatus::Success => ToolCallStatus::Success,
        ToolStatus::Failed => ToolCallStatus::Failed,
        ToolStatus::Cancelled => ToolCallStatus::Cancelled,
    }
}

/// The turn's structural status for the one the table stored.
pub(super) fn tool_status(status: ToolCallStatus) -> ToolStatus {
    match status {
        ToolCallStatus::Success => ToolStatus::Success,
        ToolCallStatus::Failed => ToolStatus::Failed,
        ToolCallStatus::Cancelled => ToolStatus::Cancelled,
    }
}

/// The current instant, in milliseconds since the Unix epoch.
pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// The keys `saved` holds beyond `before`: the entries the turn persisted.
///
/// A turn whose own compaction spliced the log needs no second baseline here: a
/// splice removes the keys of the entries it replaced and adds one, so a removed
/// key is simply absent from `saved` and the summary's own key is named as the
/// turn's entry — which is what wrote it.
pub fn new_keys(saved: &[MessageKey], before: Option<&[MessageKey]>) -> Option<Vec<MessageKey>> {
    let before = before?;
    Some(
        saved
            .iter()
            .copied()
            .filter(|key| !before.contains(key))
            .collect(),
    )
}

/// rig's keys of `entries`, as the database stores them.
pub fn entry_keys<'a>(
    entries: impl IntoIterator<Item = rig::conversation::EntryRef<'a>>,
) -> Vec<MessageKey> {
    entries
        .into_iter()
        .map(|entry| MessageKey {
            made: entry.made as i64,
            id: entry.id.get() as i64,
        })
        .collect()
}

// endregion:    --- Support

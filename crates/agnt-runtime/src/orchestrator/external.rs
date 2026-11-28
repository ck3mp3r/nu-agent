//! The runtime-owned external task vocabulary.
//!
//! An external task is work that arrives from outside this agent: the caller
//! already minted the conversation context and the prompt, so an
//! [`ExternalTask`] carries both. The agent only needs to dispatch the turn, or
//! report back through an [`ExternalTaskStore`] when it cannot.
//!
//! The projection records below are the runtime's own shape for a protocol task:
//! data only, every field typed, nothing reduced to prose. The transport crate
//! converts into them once at its bridge, so this crate never depends on it.

use std::collections::HashMap;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

// region:    --- Types

/// One content part of an external message or artifact.
///
/// The variant IS the kind: a part cannot claim a kind whose content it does not
/// carry, so no combination of fields can describe a state the protocol forbids.
/// The record serializes exactly as the transport's `Part` does — untagged, each
/// kind's content wrapped under its key — so a reader of the dispatch block reads
/// the wire shape, never a dialect of this crate's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExternalPart {
    /// Text the sender wrote: `{"text": …}`.
    Text { text: String },
    /// A file the sender points at: `{"file": {…}}`.
    File { file: ExternalFileContent },
    /// Structured data: `{"data": {…}}`.
    Data { data: ExternalDataContent },
}

/// The content of a file part, keyed as the wire keys it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalFileContent {
    /// Where the file is served from.
    pub url: String,
    /// The file's name.
    pub filename: String,
    /// The file's media type.
    #[serde(rename = "mediaType")]
    pub media_type: String,
}

/// The content of a data part, keyed as the wire keys it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalDataContent {
    /// The data's media type.
    #[serde(rename = "mediaType")]
    pub media_type: String,
    /// The data itself.
    pub schema: Value,
}

/// Who authored an external message, spelled as the wire spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExternalRole {
    #[serde(rename = "ROLE_USER")]
    User,
    #[serde(rename = "ROLE_AGENT")]
    Agent,
}

/// One message exchanged with an external caller or agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalMessage {
    /// Who wrote the message.
    pub role: ExternalRole,
    /// The message content, every part typed.
    pub parts: Vec<ExternalPart>,
    /// The sender's identifier for this message.
    #[serde(rename = "messageId")]
    pub message_id: String,
    /// Protocol extensions the message opts into.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Vec<String>>,
    /// Free-form message metadata, as the sender sent it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, Value>>,
}

/// One artifact a remote task produced.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalArtifact {
    /// The producer's identifier for this artifact.
    #[serde(rename = "artifactId")]
    pub artifact_id: String,
    /// The artifact's display name, when it named one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The artifact content, every part typed: the result payload.
    pub parts: Vec<ExternalPart>,
    /// Free-form artifact metadata, as the producer sent it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, Value>>,
}

/// The state of an external task, spelled as the wire spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExternalTaskState {
    #[serde(rename = "TASK_STATE_UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "TASK_STATE_SUBMITTED")]
    Submitted,
    #[serde(rename = "TASK_STATE_WORKING")]
    Working,
    #[serde(rename = "TASK_STATE_INPUT_REQUIRED")]
    InputRequired,
    #[serde(rename = "TASK_STATE_COMPLETED")]
    Completed,
    #[serde(rename = "TASK_STATE_FAILED")]
    Failed,
    #[serde(rename = "TASK_STATE_CANCELED")]
    Canceled,
    #[serde(rename = "TASK_STATE_REJECTED")]
    Rejected,
    #[serde(rename = "TASK_STATE_AUTH_REQUIRED")]
    AuthRequired,
}

/// The status of an external task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalTaskStatus {
    /// The state the producer reported.
    pub state: ExternalTaskState,
    /// The instant the producer reported the state.
    #[serde(serialize_with = "serialize_timestamp_z")]
    pub timestamp: DateTime<Utc>,
    /// The status message the producer attached, when it attached one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<ExternalMessage>,
}

/// The complete projection of a protocol task.
///
/// Every field the producer sends has a field here, keyed as the transport keys
/// it: the parent task id, the status message and instant, the history, the
/// artifacts (the result payload), the creation instant, and the metadata. A
/// consumer renders what it needs from this record; nothing downstream has to
/// fetch the task again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalTaskRecord {
    /// The producer-assigned task id.
    pub id: String,
    /// The conversation context the task belongs to, when it named one.
    #[serde(rename = "contextId", skip_serializing_if = "Option::is_none")]
    pub context_id: Option<String>,
    /// The task that spawned this one, when it named one.
    #[serde(rename = "parentTaskId", skip_serializing_if = "Option::is_none")]
    pub parent_task_id: Option<String>,
    /// The task's status.
    pub status: ExternalTaskStatus,
    /// The messages exchanged so far, when the producer reported them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<ExternalMessage>>,
    /// The artifacts the task produced.
    pub artifacts: Vec<ExternalArtifact>,
    /// When the producer minted the task, when it reported the instant. The
    /// transport keeps this key's snake case, so the record does too.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_opt_timestamp_z"
    )]
    pub created_at: Option<DateTime<Utc>>,
    /// Free-form task metadata, as the producer sent it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, Value>>,
}

#[cfg(test)]
#[path = "../../test/orchestrator/external.rs"]
mod external_test;

/// A task that arrived from an external caller.
///
/// The `context_id` is already resolved at the boundary that accepted the
/// task — the loop never mints one — so the loop attaches the session it names.
pub struct ExternalTask {
    /// Caller-assigned identifier of this task.
    pub task_id: String,
    /// Conversation context the turn belongs to.
    pub context_id: String,
    /// The prompt to run for this task.
    pub prompt: String,
    /// The message the caller sent, every part typed.
    pub message: ExternalMessage,
    /// The URL the caller says it serves from, when it named one.
    pub sender_url: String,
    /// The task this one was spawned by, when the caller named one.
    pub parent_task_id: Option<String>,
}

/// A completion notification for a task this agent sent elsewhere.
///
/// The `task_id` names the REMOTE task, so it keys the notification on its way
/// to the prompt queue but never becomes a local attribution: the turn a
/// completion runs is the agent's own, not a turn for a task a caller handed
/// this agent.
pub struct ExternalCompletion {
    /// Identifier of the remote task that reached a terminal state.
    pub task_id: String,
    /// The prompt to run for this completion.
    pub prompt: String,
    /// The local label of the peer this task was sent to.
    pub agent_label: String,
    /// The terminal task the notification reported, every field carried.
    pub task: ExternalTaskRecord,
}

/// The rejection seam for external tasks.
///
/// A task whose caller transitioned it to a running state must reach a terminal
/// state even though no turn can run for it, so the loop reports the rejection
/// through this store instead of dropping the task.
pub trait ExternalTaskStore {
    /// Record `task_id` as rejected, with `reason` as the recorded cause.
    fn reject_task(&self, task_id: &str, reason: &str) -> core::result::Result<(), String>;

    /// Whether `task_id` already holds a terminal state in the store.
    ///
    /// A cancel reaches the store before its signal reaches the loop, so the
    /// loop reads this at dispatch: a task the caller already ended must not
    /// start a turn. The default answers `false` — a store that cannot report
    /// state lets every queued prompt dispatch as before.
    fn is_task_terminal(&self, _task_id: &str) -> bool {
        false
    }
}

// endregion: --- Types

// region:    --- Implementations

impl ExternalCompletion {
    /// The carried record as one JSON block, derived on use.
    ///
    /// The dispatch appends this to the turn input so the model reads the result
    /// from the turn instead of fetching the task again. Nothing stores it: it is
    /// serialized once per dispatch, straight from the carried record, and it is
    /// the same record a consumer would otherwise have to ask for.
    ///
    /// `None` only if the derived serializers of these data-only records fail,
    /// which they cannot: every key is a `String` and every value is already a
    /// JSON value. The dispatch is the only caller, so the method stays
    /// crate-private: an unconsumed public surface is a violation the ARCH-6
    /// ledger records, and this composition adds none.
    pub(crate) fn payload_json(&self) -> Option<String> {
        serde_json::to_string(&self.task).ok()
    }
}

/// The default store: no external task store is configured.
///
/// Used as the type-parameter default so loop construction sites that wire no
/// external task store keep compiling unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoExternalTaskStore;

impl ExternalTaskStore for NoExternalTaskStore {
    fn reject_task(&self, _task_id: &str, _reason: &str) -> core::result::Result<(), String> {
        Err("no external task store configured".to_string())
    }
}

// endregion: --- Implementations

// region:    --- Functions

/// Derive the internal session-store key for an external `context_id`.
///
/// The returned key is `{prefix}-{context_id}`, where `prefix` is the path-hash
/// prefix that scopes sessions to a working directory. The key format IS the
/// mapping — no registry is needed.
pub fn external_session_key(prefix: &str, context_id: &str) -> String {
    format!("{prefix}-{context_id}")
}

// endregion: --- Functions

// region:    --- Support

/// Serialize an instant as the transport does: RFC 3339, millisecond precision,
/// a fixed `Z` offset (`2023-11-14T22:13:20.000Z`).
///
/// The behavior is the transport's, re-implemented here rather than imported:
/// this crate must not depend on the transport crate.
fn serialize_timestamp_z<S>(
    instant: &DateTime<Utc>,
    serializer: S,
) -> core::result::Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&instant.to_rfc3339_opts(SecondsFormat::Millis, true))
}

/// Serialize an optional instant the same way; `None` stays JSON `null`.
fn serialize_opt_timestamp_z<S>(
    instant: &Option<DateTime<Utc>>,
    serializer: S,
) -> core::result::Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match instant {
        Some(instant) => serialize_timestamp_z(instant, serializer),
        None => serializer.serialize_none(),
    }
}

// endregion: --- Support

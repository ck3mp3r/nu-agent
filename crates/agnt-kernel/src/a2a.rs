//! The A2A task records — the typed projection of a protocol task.
//!
//! Data only: identity, status, content, and the peer label. Nothing here is
//! drawn. A surface that needs a row derives it from these fields, so a live row
//! and a replayed one cannot disagree.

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

/// A task that reached a terminal state, as its transcript row carries it.
///
/// The record is the whole data: the task the peer reported and the local label
/// of the peer it was sent to. How the row reads is derived from these fields by
/// [`A2aTaskRecord::display_line`], never stored beside them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct A2aTaskRecord {
    /// The terminal task, as the peer reported it.
    pub task: ExternalTaskRecord,
    /// The label of the local peer the task was sent to.
    pub agent_label: String,
}

// endregion: --- Types

// region:    --- Implementations

impl A2aTaskRecord {
    /// The one-line rendering of this row.
    ///
    /// Derived from typed fields only: the short task id, the peer label, and the
    /// state read through its enum. No consumer of the record ever parses text to
    /// decide what a row says, and nothing here inspects a rendered string.
    pub fn display_line(&self) -> String {
        format!(
            "[A2A] Task {} by {}: {}.",
            short_id(&self.task.id),
            self.agent_label,
            state_label(self.task.status.state)
        )
    }
}

// endregion: --- Implementations

// region:    --- Support

/// The first 8 bytes of an id, like a git SHA prefix; shorter ids pass through.
fn short_id(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// The uppercase short state label, without the `TASK_STATE_` prefix.
fn state_label(state: ExternalTaskState) -> &'static str {
    match state {
        ExternalTaskState::Unspecified => "UNSPECIFIED",
        ExternalTaskState::Submitted => "SUBMITTED",
        ExternalTaskState::Working => "WORKING",
        ExternalTaskState::InputRequired => "INPUT_REQUIRED",
        ExternalTaskState::Completed => "COMPLETED",
        ExternalTaskState::Failed => "FAILED",
        ExternalTaskState::Canceled => "CANCELED",
        ExternalTaskState::Rejected => "REJECTED",
        ExternalTaskState::AuthRequired => "AUTH_REQUIRED",
    }
}

/// Serialize an instant as the transport does: RFC 3339, millisecond precision,
/// a fixed `Z` offset (`2023-11-14T22:13:20.000Z`).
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

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::artifact::Artifact;
use super::message::Message;
use super::part::Part;
use super::serde_helpers::{deserialize_opt_rfc3339_flexible, serialize_opt_rfc3339_z};
use super::task_state::TaskState;
use super::task_status::TaskStatus;

// ---------------------------------------------------------------------------
// IncomingTask — event channel type for received tasks
// ---------------------------------------------------------------------------

/// An incoming task received from a remote A2A agent via the HTTP API.
///
/// This is delivered to consumers via the event channel obtained from
/// [`A2aServer::take_incoming_task_receiver`].
#[derive(Clone, Debug)]
pub struct IncomingTask {
    /// The server-assigned UUID of the task.
    pub task_id: String,
    /// The deserialised user message.
    pub message: Message,
    /// The `senderUrl` sent by the remote agent (may be empty).
    pub sender_url: String,
    /// Optional multi-turn conversation context identifier.
    pub context_id: Option<String>,
    /// Optional identifier of the parent task that spawned this one.
    pub parent_task_id: Option<String>,
}

impl IncomingTask {
    /// Joins the `Part::Text` parts of the message with a single space.
    pub(crate) fn text(&self) -> String {
        self.message
            .parts
            .iter()
            .filter_map(|p| match p {
                Part::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Formats the task as an LLM prompt with a metadata footer.
    pub fn to_prompt(&self) -> String {
        let mut prompt = format!(
            "[A2A] {}\n\nProcess this request and respond with your answer. Your response will be automatically delivered as the task result.",
            self.text()
        );
        prompt.push_str("\n\n---\nTask ID: ");
        prompt.push_str(&self.task_id);
        if !self.sender_url.is_empty() {
            prompt.push_str("\nFrom: ");
            prompt.push_str(&self.sender_url);
        }
        if let Some(context_id) = &self.context_id {
            prompt.push_str("\nContext: ");
            prompt.push_str(context_id);
        }
        prompt
    }
}

// ---------------------------------------------------------------------------
// A2aCompletionEvent
// ---------------------------------------------------------------------------

/// A completion notification delivered when a remote agent finishes
/// processing a task that was sent via `tasks.send`.
///
/// This is produced by a background SSE watcher and delivered to the agent
/// runtime via a shared channel, so the LLM sees a completion message on
/// the next turn without having to poll.
///
/// The event carries the terminal [`Task`] whole: the parent task id, the
/// status message and instant, the history, the artifacts (the result payload),
/// the creation instant, and the metadata all reach the runtime as the remote
/// reported them. What a consumer renders from them is the consumer's business,
/// so no field is dropped on the way in.
#[derive(Clone, Debug)]
pub struct A2aCompletionEvent {
    /// The terminal task, as the remote reported it.
    pub task: Task,
    /// The label of the local peer the task was sent to.
    pub agent_name: String,
}

impl A2aCompletionEvent {
    /// The completed task's id.
    pub fn task_id(&self) -> &str {
        &self.task.id
    }

    /// The conversation context id the remote assigned, when it assigned one.
    /// The orchestrator reuses it to send follow-up tasks into the same session.
    pub(crate) fn context_id(&self) -> Option<&str> {
        self.task.context_id.as_deref()
    }

    /// The terminal state the remote reported.
    pub(crate) fn status(&self) -> &TaskState {
        &self.task.status.state
    }

    /// Formats the completion event as a compact signal-only LLM prompt.
    ///
    /// The prompt names the task and agent with 8-char ID prefixes, states the
    /// terminal status as an uppercase label, and instructs the LLM to call
    /// `tasks_get` for the details. A context line is appended when the carried
    /// task names one.
    pub fn to_prompt(&self) -> String {
        let mut prompt = format!(
            "[A2A] Task {} by {}: {}. Call tasks_get for details.",
            short_id(self.task_id()),
            self.agent_name,
            state_label(self.status())
        );
        if let Some(context_id) = self.context_id() {
            prompt.push_str(&format!(
                "\n\nContext: {} (reuse in tasks_send to continue session, omit for new session)",
                short_id(context_id)
            ));
        }
        prompt
    }
}

// ---------------------------------------------------------------------------
// Support
// ---------------------------------------------------------------------------

/// Truncates an ID to its first 8 characters, like a git SHA prefix.
///
/// IDs shorter than 8 characters (e.g. `"task-2"`) are returned unchanged.
fn short_id(id: &str) -> &str {
    id.get(..id.len().min(8)).unwrap_or(id)
}

/// Uppercase short state label without the `TASK_STATE_` prefix.
fn state_label(state: &TaskState) -> &'static str {
    match state {
        TaskState::Unspecified => "UNSPECIFIED",
        TaskState::Submitted => "SUBMITTED",
        TaskState::Working => "WORKING",
        TaskState::InputRequired => "INPUT_REQUIRED",
        TaskState::Completed => "COMPLETED",
        TaskState::Failed => "FAILED",
        TaskState::Canceled => "CANCELED",
        TaskState::Rejected => "REJECTED",
        TaskState::AuthRequired => "AUTH_REQUIRED",
    }
}

// ---------------------------------------------------------------------------
// TaskEvent — notification channel event for live subscribers
// ---------------------------------------------------------------------------

/// An event sent to subscribed SSE clients when a task's status changes or
/// an artifact is added.
#[derive(Clone, Debug, Serialize)]
pub enum TaskEvent {
    StatusChanged { task_id: String, status: TaskStatus },
    ArtifactAdded { task_id: String, artifact: Artifact },
}

// ---------------------------------------------------------------------------
// Task (A2A spec §9.3)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    #[serde(rename = "contextId", skip_serializing_if = "Option::is_none")]
    pub context_id: Option<String>,
    #[serde(rename = "parentTaskId", skip_serializing_if = "Option::is_none")]
    pub parent_task_id: Option<String>,
    pub status: TaskStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<Message>>,
    pub artifacts: Vec<Artifact>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(
        serialize_with = "serialize_opt_rfc3339_z",
        deserialize_with = "deserialize_opt_rfc3339_flexible"
    )]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, Value>>,
}

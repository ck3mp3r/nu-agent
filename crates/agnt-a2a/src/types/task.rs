use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::artifact::Artifact;
use super::message::Message;
use super::part::Part;
use super::serde_helpers::{deserialize_opt_rfc3339_flexible, serialize_opt_rfc3339_z};
use super::task_status::TaskStatus;

// ---------------------------------------------------------------------------
// IncomingTask — event channel type for received tasks
// ---------------------------------------------------------------------------

/// An incoming task received from a remote A2A agent via the HTTP API.
///
/// This is delivered to consumers via the event channel obtained from
/// [`A2aServer::take_incoming_task_receiver`](crate::A2aServer::take_incoming_task_receiver).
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

    /// Formats the task as the prompt the receiving turn starts with.
    ///
    /// The line carries the text and nothing else: the task id, the sender and
    /// the context travel in the record the runtime already holds, so a footer
    /// here would only duplicate them as prose the model has to read back.
    pub fn to_prompt(&self) -> String {
        format!("[A2A] {}", self.text())
    }
}

// ---------------------------------------------------------------------------
// A2aCompletionEvent
// ---------------------------------------------------------------------------

/// A completion notification delivered when a remote agent finishes
/// processing a task that was sent via `tasks.send`.
///
/// This is produced by a background SSE watcher and delivered to the agent
/// runtime via a shared channel.
///
/// The event carries the terminal [`Task`] whole: the parent task id, the
/// status message and instant, the history, the artifacts (the result payload),
/// the creation instant, and the metadata all reach the runtime as the remote
/// reported them. What a consumer renders from them is the consumer's business,
/// so no field is dropped on the way in and no rendering is derived here: the
/// runtime draws its row from the typed record.
#[derive(Clone, Debug)]
pub struct A2aCompletionEvent {
    /// The terminal task, as the remote reported it.
    pub task: Task,
    /// The label of the local peer the task was sent to.
    pub agent_name: String,
}

impl A2aCompletionEvent {
    /// The completion event for `task`, or `None` when it binds to no task the
    /// watcher subscribed to.
    ///
    /// The watcher owns the id it subscribed to, so a record naming any other
    /// task is refused here, before it can leave this boundary: nothing
    /// downstream can tell a spliced record from a real one once it has reached
    /// the loop.
    pub(crate) fn from_task(
        task: Task,
        agent_name: &str,
        subscribed_task_id: &str,
    ) -> Option<Self> {
        match crate::identity::accept_task_binding(subscribed_task_id, &task.id) {
            Ok(()) => Some(Self {
                task,
                agent_name: agent_name.to_string(),
            }),
            Err(refusal) => {
                log::warn!("dropping A2A completion for task {subscribed_task_id}: {refusal}");
                None
            }
        }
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

impl TaskEvent {
    /// This event in the A2A StreamResponse JSON format (spec §4.2.1, §4.2.2,
    /// §4.3.3).
    ///
    /// `StatusChanged` becomes `{"statusUpdate": {...}}` and `ArtifactAdded`
    /// becomes `{"artifactUpdate": {...}}` — the same shape the SSE handlers
    /// emit. `context_id` is included when the task has one.
    pub(crate) fn stream_response(&self, context_id: Option<&str>) -> Value {
        match self {
            Self::StatusChanged { task_id, status } => {
                let mut update = serde_json::json!({
                    "taskId": task_id,
                    "status": status,
                });
                if let Some(ctx) = context_id {
                    update["contextId"] = serde_json::json!(ctx);
                }
                serde_json::json!({ "statusUpdate": update })
            }
            Self::ArtifactAdded { task_id, artifact } => {
                let mut update = serde_json::json!({
                    "taskId": task_id,
                    "artifact": artifact,
                });
                if let Some(ctx) = context_id {
                    update["contextId"] = serde_json::json!(ctx);
                }
                serde_json::json!({ "artifactUpdate": update })
            }
        }
    }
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

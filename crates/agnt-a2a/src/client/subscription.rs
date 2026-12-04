use serde_json::Value;

use crate::identity::BoundIdentity;
use crate::*;

// ---------------------------------------------------------------------------
// SubscriptionRecord
// ---------------------------------------------------------------------------

/// One subscription's accumulated record.
///
/// The stream names the task it reports on in every event, so this holds the
/// identifiers the stream has bound to the subscribed task together with the
/// artifacts it has collected. An event that names anything else is refused
/// here, before it can reach the returned task: nothing downstream can tell a
/// spliced record from a real one once the stream has closed.
pub(super) struct SubscriptionRecord {
    identity: BoundIdentity,
    artifacts: Vec<Artifact>,
}

impl SubscriptionRecord {
    /// An empty record bound to the subscribed task `task_id`.
    pub(super) fn new(task_id: &str) -> Self {
        Self {
            identity: BoundIdentity::new(task_id),
            artifacts: Vec::new(),
        }
    }

    /// Fold one `StreamResponse` event into the record.
    ///
    /// `Ok(Some(task))` when the event reports a terminal state, `Ok(None)` when
    /// the stream continues, and `Err` when the event does not bind to the
    /// subscribed task.
    pub(super) fn absorb(&mut self, event: &Value) -> Result<Option<Task>, A2aError> {
        if let Some(task) = event.get("task") {
            return self.absorb_task(task);
        }
        if let Some(update) = event.get("statusUpdate") {
            return self.absorb_status_update(update);
        }
        if let Some(update) = event.get("artifactUpdate") {
            self.absorb_artifact_update(update)?;
        }
        Ok(None)
    }

    /// Fold a full `{"task": …}` event.
    fn absorb_task(&mut self, event: &Value) -> Result<Option<Task>, A2aError> {
        let Ok(task) = serde_json::from_value::<Task>(event.clone()) else {
            return Ok(None);
        };
        self.identity.accept_task(&task.id)?;
        self.identity.accept_context(task.context_id.as_deref())?;
        self.absorb_messages(task.status.message.as_ref(), task.history.as_deref())?;
        for artifact in &task.artifacts {
            self.push_artifact(artifact.clone());
        }
        Ok(task.status.state.is_terminal().then_some(task))
    }

    /// Fold a `{"statusUpdate": …}` event.
    fn absorb_status_update(&mut self, update: &Value) -> Result<Option<Task>, A2aError> {
        if let Some(task_id) = update.get("taskId").and_then(Value::as_str) {
            self.identity.accept_task(task_id)?;
        }
        if let Some(context_id) = update.get("contextId").and_then(Value::as_str) {
            self.identity.accept_context(Some(context_id))?;
        }
        let Some(status_value) = update.get("status") else {
            return Ok(None);
        };
        let Ok(status) = serde_json::from_value::<TaskStatus>(status_value.clone()) else {
            return Ok(None);
        };
        self.absorb_messages(status.message.as_ref(), None)?;
        if !status.state.is_terminal() {
            return Ok(None);
        }
        Ok(Some(Task {
            id: self.identity.task_id().to_string(),
            context_id: self.identity.context_id().map(str::to_string),
            parent_task_id: None,
            status,
            history: None,
            artifacts: std::mem::take(&mut self.artifacts),
            created_at: None,
            metadata: None,
        }))
    }

    /// Fold an `{"artifactUpdate": …}` event.
    fn absorb_artifact_update(&mut self, update: &Value) -> Result<(), A2aError> {
        if let Some(task_id) = update.get("taskId").and_then(Value::as_str) {
            self.identity.accept_task(task_id)?;
        }
        if let Some(artifact) = update.get("artifact")
            && let Ok(artifact) = serde_json::from_value::<Artifact>(artifact.clone())
        {
            self.push_artifact(artifact);
        }
        Ok(())
    }

    /// Bind every message id a record carries: a message id names a message, so
    /// an id the record already uses for a task or a context is refused.
    fn absorb_messages(
        &self,
        status_message: Option<&Message>,
        history: Option<&[Message]>,
    ) -> Result<(), A2aError> {
        for message in status_message
            .into_iter()
            .chain(history.unwrap_or_default())
        {
            self.identity.accept_message(&message.message_id)?;
        }
        Ok(())
    }

    /// Collect `artifact` unless its id is already collected.
    fn push_artifact(&mut self, artifact: Artifact) {
        let known = self
            .artifacts
            .iter()
            .any(|existing| existing.artifact_id == artifact.artifact_id);
        if !known {
            self.artifacts.push(artifact);
        }
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/client/subscription.rs"]
mod subscription_test;

// endregion: --- Tests

use serde_json::Value;

use super::{A2aToolContext, ToolResult};
use crate::*;

impl A2aToolContext {
    /// List the tasks `params` filter for: the named agent's, or the local
    /// store's when no agent is named.
    pub(crate) async fn list(&self, params: Value) -> ToolResult {
        let status = match params.get("status").and_then(|v| v.as_str()) {
            None => None,
            Some(s) => Some(TaskState::try_from(s).map_err(|e| format!("Invalid status: {e}"))?),
        };

        // If targeting a specific agent, delegate to the client
        if let Some(target) = params.get("target").and_then(|v| v.as_str()) {
            let peer = self
                .cache
                .get(target)
                .ok_or_else(|| format!("Agent '{target}' not found"))?;

            let tasks = list_tasks(&self.client, &peer.url, status)
                .await
                .map_err(|e| format!("A2A error: {e}"))?;

            return Ok(serde_json::json!({ "tasks": tasks }));
        }

        // No target: list from the local task store
        match self.task_store.as_ref() {
            Some(store) => {
                let (tasks, _) = store.list_tasks_filtered(status, None, 50, None);
                Ok(serde_json::json!({ "tasks": tasks }))
            }
            None => Ok(serde_json::json!({ "tasks": [] })),
        }
    }
}

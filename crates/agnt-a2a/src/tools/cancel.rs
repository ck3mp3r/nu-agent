use serde_json::Value;

use super::{A2aToolContext, ToolResult};
use crate::*;

impl A2aToolContext {
    /// Cancel the task `params` names on the agent it names.
    pub(crate) async fn cancel(&self, params: Value) -> ToolResult {
        let task_id = params
            .get("taskId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Missing required parameter: 'taskId'".to_string())?;
        let target = params
            .get("target")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Missing required parameter: 'target'".to_string())?;

        let peer = self
            .cache
            .get(target)
            .ok_or_else(|| format!("Agent '{target}' not found"))?;

        let task_id = super::resolve::resolve_task_id(&self.client, &peer.url, task_id).await?;

        let task = cancel_task(&self.client, &peer.url, &task_id)
            .await
            .map_err(|e| format!("A2A error: {e}"))?;

        Ok(serde_json::json!({
            "taskId": task.id,
            "state": task.status.state,
        }))
    }
}

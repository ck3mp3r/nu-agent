use super::audit::{AuditEntry, AuditLogger, AuditResult};
use super::closure::ClosureEvaluator;
use super::handler::{ErrorRecord, ToolErrorKind};
use chrono::Utc;
use serde_json::Value as JsonValue;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout as tokio_timeout;

#[derive(Clone)]
pub struct ToolExecutor {
    engine: Arc<dyn ClosureEvaluator>,
    audit_logger: Arc<AuditLogger>,
    timeout: Duration,
}

impl ToolExecutor {
    pub fn new(
        engine: Arc<dyn ClosureEvaluator>,
        audit_logger: Arc<AuditLogger>,
        timeout: Duration,
    ) -> Self {
        Self {
            engine,
            audit_logger,
            timeout,
        }
    }

    /// Invoke the script tool registered under `name` with timeout enforcement.
    ///
    /// The call's arguments and its result are JSON: the evaluator converts at
    /// its own edge, so no engine type crosses the executor's seam.
    ///
    /// # Returns
    ///
    /// * `Ok(JsonValue)` - The tool's result as JSON
    /// * `Err(ErrorRecord)` with kind `ToolErrorKind::Timeout` - If
    ///   execution exceeds the configured timeout
    /// * `Err(ErrorRecord)` with kind `ToolErrorKind::Other` - If the
    ///   evaluator refuses or fails the call
    pub async fn invoke_tool(
        &self,
        name: &str,
        args: &JsonValue,
    ) -> Result<JsonValue, ErrorRecord> {
        let start = Instant::now();
        let tool_name = name.to_string();

        // Execute the tool with timeout enforcement. The evaluator is
        // synchronous, so we spawn_blocking to avoid blocking the async runtime.
        let engine = Arc::clone(&self.engine);
        let name = name.to_string();
        let arguments = args.clone();

        let result = tokio_timeout(self.timeout, async move {
            tokio::task::spawn_blocking(move || engine.eval_tool(&name, &arguments)).await
        })
        .await;

        // Handle the nested Result from timeout, spawn_blocking and the
        // evaluator, and prepare both the return value and audit result.
        let (audit_result, return_value) = match result {
            // Timeout succeeded, spawn_blocking succeeded, the tool answered
            Ok(Ok(Ok(value))) => (AuditResult::Ok(value.clone()), Ok(value)),
            // Timeout succeeded, spawn_blocking succeeded, the tool failed
            Ok(Ok(Err(error))) => {
                let message = format!("Tool execution failed: {error}");
                (
                    AuditResult::Err(format!("Execution error: {message}")),
                    Err(ErrorRecord::new(ToolErrorKind::Other, message)),
                )
            }
            // Timeout succeeded, spawn_blocking failed (task panic)
            Ok(Err(join_error)) => {
                let message =
                    format!("Tool execution failed: Closure execution panicked: {join_error}");
                (
                    AuditResult::Err(format!("Closure execution panicked: {join_error}")),
                    Err(ErrorRecord::new(ToolErrorKind::Other, message)),
                )
            }
            // Timeout elapsed
            Err(_elapsed) => (
                AuditResult::Err(format!("Timeout after {:?}", self.timeout)),
                Err(ErrorRecord::new(
                    ToolErrorKind::Timeout,
                    format!("Tool '{tool_name}' timed out after {:?}", self.timeout),
                )),
            ),
        };
        let duration = start.elapsed();

        // Log the execution (both success and failure)
        let audit_entry = AuditEntry {
            timestamp: Utc::now(),
            tool_name,
            args: args.clone(),
            result: audit_result,
            duration_ms: duration.as_millis() as u64,
        };

        // Log audit entry (don't fail the call if audit fails - just warn)
        if let Err(e) = self.audit_logger.log(audit_entry).await {
            eprintln!("Warning: Failed to log audit entry: {e}");
        }

        return_value
    }

    pub fn engine(&self) -> &dyn ClosureEvaluator {
        self.engine.as_ref()
    }
}

#[cfg(test)]
#[path = "../../test/tools/executor.rs"]
mod executor_test;

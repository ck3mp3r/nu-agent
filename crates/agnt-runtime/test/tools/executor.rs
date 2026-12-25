use std::time::Duration;

// ---------------------------------------------------------------------------
// Behavioral tests: closure invocation, audit logging, result handling
// ---------------------------------------------------------------------------

use super::*;

use std::path::PathBuf;
use std::sync::Mutex;

use crate::error::RuntimeError;
use serde_json::json;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// A scripted engine: `eval_tool` sleeps for `delay`, records the name and
/// arguments it was handed, then returns the queued reply (or null when the
/// queue is empty).
struct MockEngine {
    reply: Mutex<Option<core::result::Result<serde_json::Value, RuntimeError>>>,
    received: Mutex<Vec<(String, serde_json::Value)>>,
    delay: Duration,
}

impl MockEngine {
    fn replying(reply: core::result::Result<serde_json::Value, RuntimeError>) -> Self {
        Self {
            reply: Mutex::new(Some(reply)),
            received: Mutex::new(Vec::new()),
            delay: Duration::ZERO,
        }
    }

    fn delaying(delay: Duration) -> Self {
        Self {
            reply: Mutex::new(None),
            received: Mutex::new(Vec::new()),
            delay,
        }
    }

    /// The name and arguments every call handed the engine, in call order.
    fn received_calls(&self) -> Vec<(String, serde_json::Value)> {
        self.received
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl ClosureEvaluator for MockEngine {
    fn eval_tool(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> core::result::Result<serde_json::Value, RuntimeError> {
        self.received
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((name.to_string(), args.clone()));
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        self.reply
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap_or(Ok(serde_json::Value::Null))
    }
}

fn executor(engine: MockEngine, log_path: PathBuf, timeout: Duration) -> ToolExecutor {
    ToolExecutor::new(
        Arc::new(engine),
        Arc::new(AuditLogger::new(log_path)),
        timeout,
    )
}

fn read_log(path: &std::path::Path) -> Result<String> {
    Ok(std::fs::read_to_string(path)?)
}

// endregion: --- Test Support

#[tokio::test]
async fn test_tools_executor_invoke_tool_returns_value_and_logs_ok() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let log_path = temp.path().join("audit.log");
    let executor = executor(
        MockEngine::replying(Ok(json!(7))),
        log_path.clone(),
        Duration::from_secs(5),
    );

    // -- Exec
    let result = executor.invoke_tool("greet", &json!({ "x": 1 })).await;

    // -- Check
    let value = result.map_err(|e| format!("invoke_tool must succeed: {e:?}"))?;
    assert_eq!(value, json!(7), "the tool's result crosses as JSON");

    let log = read_log(&log_path)?;
    let entry: serde_json::Value = serde_json::from_str(log.trim())?;
    assert_eq!(
        entry["tool_name"],
        json!("greet"),
        "audit log must record the tool's name, got: {log}"
    );
    assert!(
        entry["duration_ms"].is_number(),
        "audit log must record duration_ms, got: {log}"
    );
    assert_eq!(
        entry["result"],
        json!(7),
        "audit log must record the JSON result, got: {log}"
    );
    assert_eq!(
        entry["args"],
        json!({ "x": 1 }),
        "audit log must record the JSON arguments, got: {log}"
    );
    Ok(())
}

#[tokio::test]
async fn test_tools_executor_invoke_tool_propagates_the_evaluator_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let log_path = temp.path().join("audit.log");
    let executor = executor(
        MockEngine::replying(Err(RuntimeError::Custom("boom".to_string()))),
        log_path.clone(),
        Duration::from_secs(5),
    );

    // -- Exec
    let result = executor.invoke_tool("greet", &json!({ "x": 1 })).await;

    // -- Check
    let err = result.err().ok_or("an engine failure must fail the call")?;
    assert_eq!(
        err.kind,
        ToolErrorKind::Other,
        "an engine failure must surface as ToolErrorKind::Other, got: {err:?}"
    );
    assert!(
        err.message.starts_with("Tool execution failed: "),
        "the execution message must keep its prefix, got: {}",
        err.message
    );
    assert!(
        err.message.contains("boom"),
        "the engine's own sentence must reach the caller, got: {}",
        err.message
    );
    assert!(
        err.details.is_none(),
        "an executor failure must not carry details"
    );
    let log = read_log(&log_path)?;
    assert!(
        log.contains("Execution error: Tool execution failed: boom"),
        "audit log must record the execution error, got: {log}"
    );
    Ok(())
}

#[tokio::test]
async fn test_tools_executor_invoke_tool_times_out() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let log_path = temp.path().join("audit.log");
    let executor = executor(
        MockEngine::delaying(Duration::from_millis(300)),
        log_path.clone(),
        Duration::from_millis(20),
    );

    // -- Exec
    let result = executor.invoke_tool("greet", &json!({ "x": 1 })).await;

    // -- Check
    let err = result.err().ok_or("a slow tool must time out")?;
    assert_eq!(
        err.kind,
        ToolErrorKind::Timeout,
        "a slow tool must surface as ToolErrorKind::Timeout, got: {err:?}"
    );
    assert!(
        err.message.starts_with("Tool '") && err.message.ends_with("timed out after 20ms"),
        "the timeout message must keep its shape, got: {}",
        err.message
    );
    assert!(err.details.is_none(), "a timeout must not carry details");
    let log = read_log(&log_path)?;
    assert!(
        log.contains("Timeout after"),
        "audit log must record the timeout, got: {log}"
    );
    Ok(())
}

#[tokio::test]
async fn test_tools_executor_invoke_tool_survives_audit_log_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    // A log path whose parent directory does not exist: `log()` fails and the
    // executor must warn rather than fail the call.
    let log_path = temp.path().join("missing-dir").join("audit.log");
    let executor = executor(
        MockEngine::replying(Ok(json!(3))),
        log_path,
        Duration::from_secs(5),
    );

    // -- Exec
    let result = executor.invoke_tool("greet", &json!({ "x": 1 })).await;

    // -- Check
    let value = result.map_err(|e| format!("an audit failure must not fail the call: {e:?}"))?;
    assert_eq!(
        value,
        json!(3),
        "the call's JSON result survives the log failure"
    );
    Ok(())
}

/// WHEN a call names a tool, THE executor SHALL hand the evaluator that name
/// and the call's JSON arguments unchanged.
#[tokio::test]
async fn test_tools_executor_invoke_tool_passes_the_name_and_arguments() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = Arc::new(MockEngine::replying(Ok(serde_json::Value::Null)));
    let executor = ToolExecutor::new(
        engine.clone(),
        Arc::new(AuditLogger::new(temp.path().join("audit.log"))),
        Duration::from_secs(5),
    );

    // -- Exec
    let _ = executor
        .invoke_tool("greet", &json!({ "x": 1 }))
        .await
        .map_err(|e| format!("the call must reach the evaluator: {e:?}"))?;

    // -- Check
    let received = engine.received_calls();
    assert_eq!(received.len(), 1, "the call must reach the engine once");
    assert_eq!(
        received[0],
        ("greet".to_string(), json!({ "x": 1 })),
        "the evaluator must receive the tool's name and its JSON arguments"
    );
    Ok(())
}

#[tokio::test]
async fn test_tools_executor_accessor_exposes_engine() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let executor = executor(
        MockEngine::replying(Ok(serde_json::Value::Null)),
        temp.path().join("audit.log"),
        Duration::from_secs(42),
    );

    // -- Exec & Check
    assert!(
        executor.engine().eval_tool("greet", &json!({})).is_ok(),
        "the engine accessor must expose the injected engine"
    );
    Ok(())
}

//! Tests for the script-tool adapter.

use super::*;

use crate::error::RuntimeError;
use crate::tools::audit::AuditLogger;
use crate::tools::closure::{ClosureEvaluator, ClosureMetadata, ClosureParameter};
use crate::tools::handler::builtin_tool::ToolBudget;
use std::sync::Mutex;
use std::time::Duration;

type TestResult<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ================================================================
// adapt_closures → DynamicTool → ToolServer end-to-end
// ================================================================

// region:    --- Test Support

/// A scripted evaluator: `eval_tool` records every call's name and arguments it
/// receives and returns the queued reply.
///
/// `NoopEvaluator` evaluates no script tool, so the adapter's real execution
/// path is driven through this stand-in — the same `ClosureEvaluator` seam the
/// plugin host's evaluator implements.
struct RecordingEngine {
    reply: Mutex<Option<core::result::Result<serde_json::Value, RuntimeError>>>,
    received: Mutex<Vec<(String, serde_json::Value)>>,
}

impl RecordingEngine {
    fn replying(reply: core::result::Result<serde_json::Value, RuntimeError>) -> Arc<Self> {
        Arc::new(Self {
            reply: Mutex::new(Some(reply)),
            received: Mutex::new(Vec::new()),
        })
    }

    fn received_calls(&self) -> Vec<(String, serde_json::Value)> {
        self.received
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Queue the reply the next call answers with.
    fn queue(&self, reply: core::result::Result<serde_json::Value, RuntimeError>) {
        if let Ok(mut slot) = self.reply.lock() {
            *slot = Some(reply);
        }
    }
}

impl ClosureEvaluator for RecordingEngine {
    fn eval_tool(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> core::result::Result<serde_json::Value, RuntimeError> {
        if let Ok(mut received) = self.received.lock() {
            received.push((name.to_string(), args.clone()));
        }
        self.reply
            .lock()
            .map(|mut reply| reply.take())
            .unwrap_or(None)
            .unwrap_or(Ok(serde_json::Value::Null))
    }
}

fn required_param(name: &str) -> ClosureParameter {
    ClosureParameter {
        name: name.to_string(),
        is_required: true,
    }
}

fn registry_with(name: &str, params: Vec<ClosureParameter>) -> ClosureRegistry {
    let mut registry = ClosureRegistry::default();
    registry.register(name.to_string(), ClosureMetadata { params });
    registry
}

/// The budget handle a closure tool reads: `max_bytes` text cap, the image caps
/// at the config defaults.
fn text_budget(max_bytes: usize) -> ToolBudget {
    ToolBudget::from_config(&crate::config::Config {
        max_tool_result_bytes: Some(max_bytes),
        ..crate::config::Config::default()
    })
}

/// Build a `ToolExecutor` over `engine` with an audit log inside `dir`.
fn executor(engine: Arc<RecordingEngine>, dir: &std::path::Path) -> Arc<ToolExecutor> {
    Arc::new(ToolExecutor::new(
        engine,
        Arc::new(AuditLogger::new(dir.join("audit.log"))),
        Duration::from_secs(5),
    ))
}

/// Register every adapted tool on a real rig `ToolServer` and return the handle.
fn tool_server(tools: Vec<DynamicTool>) -> rig::tool::server::ToolServerHandle {
    let handle = rig::tool::server::ToolServer::new().run();
    for tool in tools {
        handle.add_dynamic_tool(tool);
    }
    handle
}

// endregion: --- Test Support

#[tokio::test]
async fn adapt_closures_returns_one_dynamic_tool_per_registered_closure() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::Value::Null));
    let mut registry = registry_with("echo", vec![required_param("x")]);
    registry.register("noop".to_string(), ClosureMetadata { params: Vec::new() });

    // -- Exec
    let tools = adapt_closures(&registry, executor(engine, temp.path()), text_budget(0))
        .map_err(|e| format!("adapt_closures must succeed: {e}"))?;

    // -- Check
    let mut names: Vec<&str> = tools.iter().map(|tool| tool.name().as_str()).collect();
    names.sort();
    assert_eq!(names, vec!["echo", "noop"]);

    let echo = tools
        .iter()
        .find(|tool| tool.name().as_str() == "echo")
        .ok_or("the echo closure must produce a tool")?;
    assert_eq!(echo.definition().description, "Nushell closure tool: echo");
    assert_eq!(
        echo.definition().parameters["properties"]["x"]["type"],
        "string"
    );
    assert_eq!(echo.definition().parameters["required"][0], "x");

    let noop = tools
        .iter()
        .find(|tool| tool.name().as_str() == "noop")
        .ok_or("the noop closure must produce a tool")?;
    assert_eq!(
        noop.definition().parameters["properties"]
            .as_object()
            .map(|props| props.len()),
        Some(0),
        "a closure without parameters must expose an empty schema"
    );
    Ok(())
}

#[tokio::test]
async fn adapt_closures_tool_invocation_converts_json_args_and_result() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::json!("closure-ran")));
    let registry = registry_with("echo", vec![required_param("x")]);
    let tools = adapt_closures(
        &registry,
        executor(Arc::clone(&engine), temp.path()),
        text_budget(0),
    )
    .map_err(|e| format!("adapt_closures must succeed: {e}"))?;
    let handle = tool_server(tools);

    // -- Exec
    let defs = handle.snapshot();
    let mut context = rig::tool::ToolContext::new();
    let result = handle
        .toolset()
        .execute("echo", r#"{"x":"hello"}"#, &mut context)
        .await;

    // -- Check
    assert!(
        defs.definitions()
            .iter()
            .any(|def| def.name.as_str() == "echo"),
        "the adapted closure must be registered on the tool server"
    );
    assert!(
        result.is_success(),
        "the closure tool call must succeed: {result:?}"
    );
    assert_eq!(
        result.output().render(),
        "\"closure-ran\"",
        "the closure result must be returned as JSON"
    );

    let received = engine.received_calls();
    assert_eq!(received.len(), 1, "the tool must be invoked exactly once");
    let call = received.first().ok_or("one invocation")?;
    assert_eq!(
        call,
        &("echo".to_string(), serde_json::json!({ "x": "hello" })),
        "the evaluator must receive the tool's name and its JSON arguments"
    );
    Ok(())
}

#[tokio::test]
async fn adapt_closures_tool_invocation_serializes_structured_result() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::json!({
        "count": 3,
        "ok": true,
        "tags": ["a", "b"]
    })));
    let registry = registry_with("stats", vec![required_param("x")]);
    let tools = adapt_closures(&registry, executor(engine, temp.path()), text_budget(0))
        .map_err(|e| format!("adapt_closures must succeed: {e}"))?;
    let handle = tool_server(tools);

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = handle
        .toolset()
        .execute("stats", r#"{"x":"ignored"}"#, &mut context)
        .await;

    // -- Check
    assert!(
        result.is_success(),
        "the closure tool call must succeed: {result:?}"
    );
    let parsed: serde_json::Value = serde_json::from_str(&result.output().render())?;
    assert_eq!(
        parsed["count"], 3,
        "an int must round-trip as a JSON number"
    );
    assert_eq!(parsed["ok"], true, "a bool must round-trip as a JSON bool");
    assert_eq!(
        parsed["tags"],
        serde_json::json!(["a", "b"]),
        "a list must round-trip as a JSON array"
    );
    Ok(())
}

#[tokio::test]
async fn adapt_closures_tool_passes_the_empty_arguments_through() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::Value::Null));
    let registry = registry_with("echo", vec![required_param("x")]);
    let tools = adapt_closures(
        &registry,
        executor(Arc::clone(&engine), temp.path()),
        text_budget(0),
    )
    .map_err(|e| format!("adapt_closures must succeed: {e}"))?;
    let handle = tool_server(tools);

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = handle.toolset().execute("echo", "{}", &mut context).await;

    // -- Check
    assert!(
        result.is_success(),
        "a call with no arguments must not fail: {result:?}"
    );
    let received = engine.received_calls();
    let call = received.first().ok_or("one invocation")?;
    assert_eq!(
        call,
        &("echo".to_string(), serde_json::json!({})),
        "a call with no arguments reaches the evaluator as the empty object"
    );
    Ok(())
}

#[tokio::test]
async fn adapt_closures_tool_truncates_output_at_max_bytes() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::json!("y".repeat(500))));
    let registry = registry_with("big", vec![required_param("x")]);
    let tools = adapt_closures(&registry, executor(engine, temp.path()), text_budget(64))
        .map_err(|e| format!("adapt_closures must succeed: {e}"))?;
    let handle = tool_server(tools);

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = handle
        .toolset()
        .execute("big", r#"{"x":"a"}"#, &mut context)
        .await;

    // -- Check
    assert!(
        result.is_success(),
        "the closure tool call must succeed: {result:?}"
    );
    let output = result.output().render();
    assert!(
        output.contains("[output truncated:"),
        "output above max_tool_result_bytes must be truncated, got: {output}"
    );
    assert!(
        output.len() < 500,
        "the truncated output must be shorter than the raw result, got {} bytes",
        output.len()
    );
    Ok(())
}

/// The closure tool reads the budget handle on every call: a write after
/// registration, as a persona switch makes, reaches the next call.
#[tokio::test]
async fn adapt_closures_tool_reads_the_budget_handle_at_call_time() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::json!("y".repeat(500))));
    let registry = registry_with("big", vec![required_param("x")]);
    let budget = text_budget(64);
    let tools = adapt_closures(
        &registry,
        executor(Arc::clone(&engine), temp.path()),
        budget.clone(),
    )
    .map_err(|e| format!("adapt_closures must succeed: {e}"))?;
    let handle = tool_server(tools);

    // -- Exec: the first call truncates at the cap the handle holds now
    let mut context = rig::tool::ToolContext::new();
    let capped = handle
        .toolset()
        .execute("big", r#"{"x":"a"}"#, &mut context)
        .await;

    // -- Exec: raise the handle the way the persona switch does, call again
    engine.queue(Ok(serde_json::json!("y".repeat(500))));
    budget.set_text_bytes(100_000);
    let mut context = rig::tool::ToolContext::new();
    let raised = handle
        .toolset()
        .execute("big", r#"{"x":"a"}"#, &mut context)
        .await;

    // -- Check
    assert!(
        capped.output().render().contains("[output truncated:"),
        "the first call must truncate at 64 bytes, got: {}",
        capped.output().render()
    );
    let raised = raised.output().render();
    assert!(
        !raised.contains("[output truncated:"),
        "the next call must read the raised cap, got: {raised}"
    );
    Ok(())
}

#[tokio::test]
async fn adapt_closures_tool_maps_engine_failure_to_tool_error() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine =
        RecordingEngine::replying(Err(RuntimeError::Custom("engine exploded".to_string())));
    let registry = registry_with("boom", vec![required_param("x")]);
    let tools = adapt_closures(&registry, executor(engine, temp.path()), text_budget(0))
        .map_err(|e| format!("adapt_closures must succeed: {e}"))?;
    let handle = tool_server(tools);

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = handle
        .toolset()
        .execute("boom", r#"{"x":"a"}"#, &mut context)
        .await;

    // -- Check
    assert!(
        !result.is_success(),
        "an engine failure must fail the tool call"
    );
    let error = result.error().ok_or("the failure must carry an error")?;
    assert_eq!(error.kind(), rig::tool::ToolErrorKind::Other);
    assert!(
        error.message().contains("engine exploded"),
        "the engine failure must stay model-visible, got: {}",
        error.message()
    );
    Ok(())
}

#[tokio::test]
async fn adapt_closures_empty_registry_returns_no_tools() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::Value::Null));

    // -- Exec
    let tools = adapt_closures(
        &ClosureRegistry::default(),
        executor(engine, temp.path()),
        text_budget(0),
    )
    .map_err(|e| format!("adapt_closures must succeed: {e}"))?;

    // -- Check
    assert!(tools.is_empty(), "an empty registry must produce no tools");
    Ok(())
}

#[tokio::test]
async fn adapt_closures_empty_closure_name_is_rejected() -> TestResult<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = RecordingEngine::replying(Ok(serde_json::Value::Null));
    let registry = registry_with("", vec![required_param("x")]);

    // -- Exec
    let result = adapt_closures(&registry, executor(engine, temp.path()), text_budget(0));

    // -- Check
    assert!(
        result.is_err(),
        "an empty closure name must be rejected before registration"
    );
    Ok(())
}

//! The Lua backend's handler faces: a lifecycle event runs the command of the
//! same name with the `{"context": {...}}` record, bounded by the handler
//! deadline, and `on_prompt` supplements the turn's prompt.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::agent_context::AgentContext;
use crate::bus::Bus;
use crate::plugin::HostServices;
use crate::plugin::PluginHost;
use crate::plugin::events::{
    LifecycleContext, LifecycleError, LifecycleEvent, LifecycleHandler, LifecycleHandlers,
    ScriptLifecycleHandler,
};
use crate::plugin::lua::LuaEngine;
use crate::plugin::on_prompt::{PluginPromptFilters, PromptBudget, ScriptPromptHandler};
use crate::types::ToolServer;

use super::support::{self, CaptureSink, Result, declared, engine, write_script};

// region:    --- Fixtures

/// A plugin that logs the context each of its two lifecycle handlers reads.
const LIFECYCLE_SCRIPT: &str = r#"
plugin_manifest({
    name = "journal",
    version = "0.1.0",
    capabilities = { "on_agent_started", "on_turn_completed" },
    tools = {},
})

function on_agent_started(context)
    log.info("started in " .. context.cwd)
    return "started"
end

function on_turn_completed(context)
    log.warn("completed: " .. context.prompt)
    return "completed"
end
"#;

/// A plugin whose handler raises: the beat it settles has no record.
const FAILING_SCRIPT: &str = r#"
function on_turn_completed(context)
    error("the journal is closed")
end
"#;

/// A handler that burns more than its deadline before it answers.
const SLOW_SCRIPT: &str = r#"
function on_agent_started(context)
    local started = os.clock()
    while os.clock() - started < 0.3 do end
    return "late"
end
"#;

/// A prompt filter that answers no augmentation at all.
const SILENT_SCRIPT: &str = r#"
function on_prompt(context)
    return nil
end
"#;

/// The context a lifecycle handler is dispatched with.
fn context() -> LifecycleContext {
    LifecycleContext {
        cwd: "/work".to_string(),
        prompt: "remember the milk".to_string(),
        ..LifecycleContext::default()
    }
}

/// The prompt filters of one engine, as the loader installs them.
fn prompt_filters(engine: LuaEngine) -> PluginPromptFilters {
    PluginPromptFilters::new([ScriptPromptHandler {
        plugin: "recall".to_string(),
        engine,
    }])
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a lifecycle event fires, THEN THE Lua function of the same name SHALL run
/// with the context record its capability declares.
#[tokio::test]
async fn test_plugin_lua_lifecycle_handler_reads_the_context_record() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let sink = CaptureSink::new();
    let script = write_script(&temp, "journal", LIFECYCLE_SCRIPT)?;
    let engine =
        LuaEngine::with_log_sink(temp.path(), HostServices::default(), sink.clone(), None)?;
    let engine = declared(engine, &script)?;
    let handler = ScriptLifecycleHandler {
        plugin: "journal".to_string(),
        engine,
        timeout: Duration::from_secs(5),
    };
    let handlers = LifecycleHandlers::new([
        (LifecycleEvent::AgentStarted, handler.clone()),
        (LifecycleEvent::TurnCompleted, handler),
    ]);

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::AgentStarted, &context())
        .await;
    handlers
        .dispatch(LifecycleEvent::TurnCompleted, &context())
        .await;

    // -- Check
    assert_eq!(
        sink.records(),
        vec![
            (log::Level::Info, "started in /work".to_string()),
            (log::Level::Warn, "completed: remember the milk".to_string()),
        ],
        "each event must run the handler of its own name with the context record"
    );
    Ok(())
}

/// WHEN a handler raises, THEN THE dispatch SHALL answer the evaluation failure
/// naming the plugin and the command.
#[tokio::test]
async fn test_plugin_lua_lifecycle_handler_error_answers_the_evaluation_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "failing",
        &support::script("failing", FAILING_SCRIPT),
    )?;
    let handler = ScriptLifecycleHandler {
        plugin: "failing-journal".to_string(),
        engine: declared(engine(temp.path())?, &script)?,
        timeout: Duration::from_secs(5),
    };

    // -- Exec
    let failure = handler
        .notify(LifecycleEvent::TurnCompleted, &context())
        .await
        .err()
        .ok_or("a handler that raises must not answer")?;

    // -- Check
    let LifecycleError::Evaluation {
        plugin,
        command,
        message,
    } = failure;
    assert_eq!(plugin, "failing-journal");
    assert_eq!(command, "on_turn_completed");
    assert!(
        message.contains("the journal is closed"),
        "the failure must carry the Lua error's own text, got {message}"
    );
    Ok(())
}

/// WHEN a handler runs past the deadline, THEN THE dispatch SHALL answer the
/// deadline instead of waiting for the script.
#[tokio::test]
async fn test_plugin_lua_lifecycle_handler_stops_at_its_deadline() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "slow", &support::script("slow", SLOW_SCRIPT))?;
    let handler = ScriptLifecycleHandler {
        plugin: "stuck".to_string(),
        engine: declared(engine(temp.path())?, &script)?,
        timeout: Duration::from_millis(50),
    };

    // -- Exec
    let started = Instant::now();
    let failure = handler
        .notify(LifecycleEvent::AgentStarted, &context())
        .await
        .err()
        .ok_or("a handler past its deadline must not answer")?;
    let waited = started.elapsed();

    // -- Check
    assert!(
        waited < Duration::from_secs(1),
        "the dispatch must stop at the deadline, not wait for the script; waited {waited:?}"
    );
    let LifecycleError::Evaluation { message, .. } = failure;
    assert!(
        message.contains("did not answer within"),
        "the failure must name the expired deadline, got {message}"
    );
    Ok(())
}

/// WHEN `on_prompt` receives the context record, THEN ITS text SHALL compose into
/// the turn's augmentation: the loaded `recall` fixture reads the prompt it
/// answers.
#[tokio::test]
async fn test_plugin_lua_on_prompt_composes_the_augmentation() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures/plugins/on-prompt");
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        crate::config::PluginConfig::default(),
    );

    // -- Exec
    host.load(&fixtures, AgentContext::default()).await;
    let composed = host
        .prompt()
        .compose("remember the milk", PromptBudget::resolve(None))
        .await;

    // -- Check
    assert_eq!(
        composed.map(|augmentation| augmentation.text().to_string()),
        Some("RECALL[remember the milk]: the user prefers tea".to_string()),
        "the loaded plugin's on_prompt must compose its text"
    );
    Ok(())
}

/// WHEN a handler answers nothing, THEN THE filter SHALL compose no augmentation.
#[tokio::test]
async fn test_plugin_lua_on_prompt_null_answers_no_augmentation() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "silent", &support::script("silent", SILENT_SCRIPT))?;
    let engine = declared(engine(temp.path())?, &script)?;
    let filters = prompt_filters(engine);

    // -- Exec
    let composed = filters
        .compose("remember the milk", PromptBudget::resolve(None))
        .await;

    // -- Check
    assert!(
        composed.is_none(),
        "a handler that answers nil must compose no augmentation, got {composed:?}"
    );
    Ok(())
}

// endregion: --- Tests

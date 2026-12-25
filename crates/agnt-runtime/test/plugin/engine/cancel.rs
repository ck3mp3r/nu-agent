//! Cancellation is the session's own: the flag the session was built with stops
//! an eval at a command boundary, and a turn's cancel reaches the tool calls and
//! nothing else.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use nu_protocol::{ShellError, Signals};

use crate::plugin::HostServices;
use crate::plugin::engine::EngineError;
use crate::plugin::host::HostLog;

use super::{EmbeddedEngine, EvalClass};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// The cancel flag is the session's own: the same script runs and then, with the
/// flag set, stops at the next command boundary instead of completing.
#[tokio::test]
async fn test_plugin_engine_cancel_stops_the_eval_at_the_next_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let flag = Arc::new(AtomicBool::new(false));
    let engine = EmbeddedEngine::with_log_sink(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
        HostLog,
        None,
    )?;
    let script = writing_script(temp.path());
    let target = temp.path().join(WRITTEN_FILE);

    // -- Exec
    engine.eval_script(&script).await?;
    std::fs::remove_file(&target)?;
    flag.store(true, Ordering::Relaxed);
    let cancelled = engine.eval_script(&script).await;

    // -- Check
    match cancelled {
        Err(EngineError::Eval(error)) if matches!(*error, ShellError::Interrupted { .. }) => {}
        other => {
            return Err(format!("a cancelled session must answer Interrupted: {other:?}").into());
        }
    }
    assert!(
        !target.exists(),
        "the eval must stop before the next command runs"
    );
    Ok(())
}

/// A turn cancel sets the session's flag so a plugin tool's `exec` can kill its
/// process group. The same cancel must leave every handler evaluation alone: a
/// beat taken by the turn it serves is a turn that ends without its record.
///
/// The classes run on ONE engine, one parse, one state — only the injected
/// `Signals` differs, and it is injected under the state lock the eval holds.
#[tokio::test]
async fn test_plugin_engine_handler_classes_ignore_the_turn_interrupt() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let flag = Arc::new(AtomicBool::new(false));
    let engine = EmbeddedEngine::with_log_sink(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
        HostLog,
        None,
    )?;
    engine.eval_script("def beat [] { 'landed' }").await?;
    flag.store(true, Ordering::Relaxed);

    // -- Exec
    let handler = engine
        .eval_command("beat", serde_json::json!({}), EvalClass::Lifecycle)
        .await;
    let prompt = engine
        .eval_command("beat", serde_json::json!({}), EvalClass::Prompt)
        .await;
    let tool = engine
        .eval_command("beat", serde_json::json!({}), EvalClass::Tool)
        .await;

    // -- Check
    assert_eq!(
        handler?.as_str(),
        Some("landed"),
        "a cancelled turn must not interrupt a lifecycle beat"
    );
    assert_eq!(
        prompt?.as_str(),
        Some("landed"),
        "a cancelled turn must not interrupt a prompt filter"
    );
    match tool {
        Err(EngineError::Eval(error)) if matches!(*error, ShellError::Interrupted { .. }) => {}
        other => {
            return Err(format!(
                "a cancelled turn must still interrupt a plugin tool call: {other:?}"
            )
            .into());
        }
    }
    Ok(())
}

/// The injected signals are restored, not kept: a handler's never-set flag must
/// not become the state a later tool call runs under. A leaked handler signal
/// would make the plugin tool family uninterruptible, which is the exec kill the
/// cancel exists for.
#[tokio::test]
async fn test_plugin_engine_class_signals_do_not_outlive_the_eval() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let flag = Arc::new(AtomicBool::new(false));
    let engine = EmbeddedEngine::with_log_sink(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
        HostLog,
        None,
    )?;
    engine.eval_script("def beat [] { 'landed' }").await?;
    engine
        .eval_command("beat", serde_json::json!({}), EvalClass::Lifecycle)
        .await?;

    // -- Exec: the flag is set AFTER a handler eval, so a handler signal left
    // behind in the state would let the tool call run through the cancel.
    flag.store(true, Ordering::Relaxed);
    let tool = engine
        .eval_command("beat", serde_json::json!({}), EvalClass::Tool)
        .await;

    // -- Check
    match tool {
        Err(EngineError::Eval(error)) if matches!(*error, ShellError::Interrupted { .. }) => Ok(()),
        other => Err(format!(
            "a tool call must read the turn's flag, not the handler's: {other:?}"
        )
        .into()),
    }
}

// endregion: --- Tests

// region:    --- Test Support

/// The file the cancel test's script writes.
const WRITTEN_FILE: &str = "must-not-exist.txt";

/// A script that writes `WRITTEN_FILE` into `dir` unless the eval stops first.
fn writing_script(dir: &Path) -> String {
    format!("'' | save --force {}", dir.join(WRITTEN_FILE).display())
}

// endregion: --- Test Support

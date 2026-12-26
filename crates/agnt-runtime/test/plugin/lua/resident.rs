//! The Lua engine's resident state: the script's top level runs once per engine,
//! every call reaches the state the declaration built, and the interrupt flag is
//! swapped for the class of each call.

use std::sync::atomic::Ordering;

use serde_json::json;

use crate::plugin::engine::{EngineError, EvalClass, ToolGate};
use crate::plugin::host::HostServices;
use crate::plugin::lua::LuaEngine;

use super::support::{self, CaptureSink, Result, declared, engine, write_script};

// region:    --- Fixtures

/// A script whose top level logs one line when the state runs it.
const LOADING_SCRIPT: &str = r#"
log.info("loaded")

function ping()
    return "pong"
end
"#;

/// A script that counts its calls in a global the top level binds.
const COUNTING_SCRIPT: &str = r#"
count = 0

function bump()
    count = count + 1
    return count
end
"#;

/// A script whose tool runs one command through the managed shell-out.
const EXEC_SCRIPT: &str = r#"
function shout()
    return exec("printf", { "x" })
end
"#;

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN `eval_command` runs twice on one declared engine, THEN THE script's top
/// level SHALL have run once: the line it logged at load arrives once, not once
/// per call.
#[tokio::test]
async fn test_plugin_lua_resident_script_runs_once_across_calls() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let sink = CaptureSink::new();
    let script = write_script(&temp, "loader", &support::script("loader", LOADING_SCRIPT))?;
    let engine =
        LuaEngine::with_log_sink(temp.path(), HostServices::default(), sink.clone(), None)?;
    let engine = declared(engine, &script)?;

    // -- Exec
    let first = engine
        .eval_command("ping", json!({}), EvalClass::Tool)
        .await?;
    let second = engine
        .eval_command("ping", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(first, json!("pong"));
    assert_eq!(second, json!("pong"));
    assert_eq!(
        sink.records(),
        vec![(log::Level::Info, "loaded".to_string())],
        "the script's top level must run once per engine, not once per call"
    );
    Ok(())
}

/// WHEN two calls run on one engine, THEN THE resident state SHALL keep the
/// global the top level bound from one call to the next.
#[tokio::test]
async fn test_plugin_lua_resident_state_keeps_a_global_across_calls() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "counter",
        &support::script("counter", COUNTING_SCRIPT),
    )?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let first = engine
        .eval_command("bump", json!({}), EvalClass::Tool)
        .await?;
    let second = engine
        .eval_command("bump", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(first, json!(1), "the first call must count one");
    assert_eq!(
        second,
        json!(2),
        "the second call must read the count the first left"
    );
    Ok(())
}

/// WHEN two evaluations overlap on one engine, THEN THE state's lock SHALL
/// serialize them: both answer, and the shared count sees both calls.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_plugin_lua_resident_concurrent_evals_answer_in_turn() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "counter",
        &support::script("counter", COUNTING_SCRIPT),
    )?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let left = engine.eval_command("bump", json!({}), EvalClass::Tool);
    let right = engine.eval_command("bump", json!({}), EvalClass::Tool);
    let (one, two) = tokio::join!(left, right);
    let mut answers = vec![one?, two?];
    answers.sort_by_key(|answer| answer.as_i64().unwrap_or_default());

    // -- Check
    assert_eq!(
        answers,
        vec![json!(1), json!(2)],
        "two overlapping calls must both answer and neither count may be lost"
    );
    Ok(())
}

/// WHEN a tool eval runs with the turn's gate raised, THEN THE `exec` bridge
/// SHALL read the flag the engine swapped in for that call, and a handler eval
/// beside it SHALL read its own never-set flag.
#[tokio::test]
async fn test_plugin_lua_resident_swaps_the_interrupt_flag_per_call() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let gate = ToolGate::new();
    let script = write_script(&temp, "sheller", &support::script("sheller", EXEC_SCRIPT))?;
    let engine = LuaEngine::new_gated(temp.path(), HostServices::default(), gate.clone())?;
    let engine = declared(engine, &script)?;
    gate.interrupt().store(true, Ordering::Relaxed);

    // -- Exec
    let handler = engine
        .eval_command("shout", json!({}), EvalClass::Lifecycle)
        .await;
    let tool = engine
        .eval_command("shout", json!({}), EvalClass::Tool)
        .await;
    gate.turn_exit();
    let cleared = engine
        .eval_command("shout", json!({}), EvalClass::Tool)
        .await;

    // -- Check
    assert_eq!(
        handler?,
        json!({ "stdout": "x", "stderr": "", "exit_code": 0 }),
        "a handler eval must read its own never-set flag, not the turn's gate"
    );
    match tool {
        Err(EngineError::Lua(message)) if message.contains("interrupted") => {}
        other => {
            return Err(
                format!("a gated tool eval must read the gate's raised flag: {other:?}").into(),
            );
        }
    }
    assert_eq!(
        cleared?,
        json!({ "stdout": "x", "stderr": "", "exit_code": 0 }),
        "a cleared gate must let the next tool eval run"
    );
    Ok(())
}

// endregion: --- Tests

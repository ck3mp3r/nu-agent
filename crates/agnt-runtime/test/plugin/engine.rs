//! The embedded engine's criteria: the surface it registers, the surface it
//! refuses, the closure contract, the blocking-pool bridge, the host env it
//! seeds, env isolation, the module-relative load of a plugin's `mod.nu`, and
//! cancellation.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use nu_protocol::{ShellError, Signals, Spanned, Value};

use crate::plugin::HostServices;
use crate::plugin::engine::{EngineError, EvalClass};
use crate::tools::closure::ClosureEvaluator;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Every name a plugin script may reach. One per family the engine claims, so a
/// family that stops being registered is caught here and not in a plugin.
const SURFACE: [&str; 9] = [
    "open",
    "save",
    "ls",
    "where",
    "each",
    "from json",
    "path join",
    "http get",
    "run-external",
];

/// Every name that would leave the session: the host process (`exit`), a child
/// the cancel flag never reaches (`start`, `watch`), the job family, and the
/// terminal families. `exec` is not here: the session has the host's managed Decl
/// under that name, never nushell's process-replacing one. `run-external` is not
/// here either: `^binary` compiles only when it is registered.
const FORBIDDEN: [&str; 8] = [
    "exit",
    "job spawn",
    "job list",
    "start",
    "watch",
    "clip copy",
    "idx find",
    "input",
];

#[tokio::test]
async fn test_plugin_engine_registers_the_nushell_surface() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let names = surface(&engine).await?;

    // -- Check
    for name in SURFACE {
        assert!(
            names.iter().any(|declared| declared == name),
            "`{name}` must be part of the session's command surface"
        );
    }
    Ok(())
}

#[tokio::test]
async fn test_plugin_engine_never_registers_an_escaping_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let names = surface(&engine).await?;

    // -- Check
    for name in FORBIDDEN {
        assert!(
            !names.iter().any(|declared| declared == name),
            "`{name}` leaves the session and must never be registered"
        );
    }
    Ok(())
}

/// `exec` in a session is the host's managed Decl, not nushell's builtin that
/// replaces or ends the host process: the session must never hand a plugin the
/// one that leaves it. The command's own description is how the session tells
/// them apart, because the name is the same.
#[tokio::test]
async fn test_plugin_engine_exec_is_the_hosts_managed_decl() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let description = engine
        .eval_script("scope commands | where name == 'exec' | get 0.description")
        .await?;

    // -- Check
    assert_eq!(
        description.as_str()?,
        "Run a command line in a managed child process.",
        "the session's `exec` must be the host's managed Decl"
    );
    Ok(())
}

/// The registered families are the real ones, not stubs: the same script a
/// plugin writes runs end to end — filesystem, filters, formats and path work.
#[tokio::test]
async fn test_plugin_engine_runs_a_script_over_real_commands() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    let target = temp.path().join("rows.txt");
    let script = format!(
        "'[{{\"n\": 2}}]' | save --force {}\nopen {} | from json | where n > 1 | get 0.n",
        target.display(),
        target.display()
    );

    // -- Exec
    let value = engine.eval_script(&script).await?;

    // -- Check
    assert_eq!(
        value.as_int()?,
        2,
        "the script's `open`, `from json` and `where` must answer real data"
    );
    assert!(
        temp.path().join("rows.txt").exists(),
        "the script's `save` must land on disk"
    );
    Ok(())
}

#[tokio::test]
async fn test_plugin_engine_eval_closure_answers_the_closures_value() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    let evaluated = engine.eval_script("{|x| $x + 1}").await?;
    let Value::Closure {
        val, internal_span, ..
    } = evaluated
    else {
        return Err(format!("a closure literal must evaluate to a closure: {evaluated:?}").into());
    };
    let closure = Spanned {
        item: *val,
        span: internal_span,
    };

    // -- Exec
    let value = engine.eval_closure(&closure, vec![Value::int(41, internal_span)], None)?;

    // -- Check
    assert_eq!(
        value.as_int()?,
        42,
        "the closure's own value must come back"
    );
    Ok(())
}

/// The engine's eval is synchronous; its host face moves the sync eval onto the
/// blocking pool. On a single-threaded runtime the timer can only fire while the
/// eval is in flight if the eval is not occupying the runtime thread, so the
/// timer winning the race is the evidence that the eval rode the pool.
#[tokio::test(flavor = "current_thread")]
async fn test_plugin_engine_eval_script_rides_the_blocking_pool() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    let mut eval = Box::pin(engine.eval_script("sleep 200ms; 'done'"));
    let timer = tokio::time::sleep(Duration::from_millis(20));
    tokio::pin!(timer);

    // -- Exec
    tokio::select! {
        () = &mut timer => {}
        finished = &mut eval => {
            return Err(format!(
                "the eval answered before the timer, so it ran on the runtime thread: {finished:?}"
            )
            .into());
        }
    }
    let value = eval.await?;

    // -- Check
    assert_eq!(value.as_str()?, "done");
    Ok(())
}

#[tokio::test]
async fn test_plugin_engine_env_writes_stay_in_the_session() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    let probe = "NU_AGENT_ENGINE_ENV_PROBE";

    // -- Exec
    engine
        .eval_script(&format!("$env.{probe} = 'session-only'"))
        .await?;
    let read = engine.eval_script(&format!("$env.{probe}")).await?;

    // -- Check
    assert!(
        std::env::var(probe).is_err(),
        "the host process environment must not gain the session's variable"
    );
    assert_eq!(
        read.as_str()?,
        "session-only",
        "the session's own stack must keep it"
    );
    Ok(())
}

/// The cancel flag is the session's own: the same script runs and then, with the
/// flag set, stops at the next command boundary instead of completing.
#[tokio::test]
async fn test_plugin_engine_cancel_stops_the_eval_at_the_next_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let flag = Arc::new(AtomicBool::new(false));
    let engine = EmbeddedEngine::new(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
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

/// A plugin is loaded from its own path, never from a bare string: the script's
/// `use` of a sibling file resolves in the plugin's directory, which is not the
/// session's cwd, so a parse that resolved it against the cwd would find nothing.
#[test]
fn test_plugin_engine_declarations_resolve_a_sibling_use() -> Result<()> {
    // -- Setup & Fixtures: the engine's cwd is not the plugin's directory, so a
    // parse that resolved `use helpers.nu` against the cwd would find nothing.
    let temp = tempfile::tempdir()?;
    let cwd = temp.path().join("cwd");
    let plugin = temp.path().join("plugins/greeter");
    std::fs::create_dir_all(&cwd)?;
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("helpers.nu"),
        "export def declared_name [] { 'greeter' }\nexport def declared_version [] { '0.1.0' }\n",
    )?;
    let script = plugin.join("mod.nu");
    std::fs::write(
        &script,
        "use helpers.nu *\n\ndef plugin_manifest [] {\n    {\n        name: (declared_name)\n        version: (declared_version)\n        capabilities: []\n        tools: []\n    }\n}\n",
    )?;
    let engine = EmbeddedEngine::new(&cwd, Signals::empty(), HostServices::default())?;

    // -- Exec
    let declarations = engine.declarations(&script)?;

    // -- Check
    let manifest = declarations.manifest.as_record()?;
    assert_eq!(
        manifest.get("name").and_then(|value| value.as_str().ok()),
        Some("greeter"),
        "the manifest's name must come from the plugin directory's helper"
    );
    assert_eq!(
        manifest
            .get("version")
            .and_then(|value| value.as_str().ok()),
        Some("0.1.0"),
        "every export of the sibling helper must resolve"
    );
    assert!(
        declarations
            .commands
            .iter()
            .any(|command| command == "plugin_manifest"),
        "the commands the script defines must still be listed"
    );
    Ok(())
}

/// A handler `def` whose body the IR compiler rejects must fail its plugin's
/// load with the compiler's own message.
///
/// The parser compiles a `def` body while it parses it and records a failure
/// instead of reporting it, so a load that reads only the parse errors registers
/// the handler with no compiled block: the plugin loads "successfully" and the
/// first handler eval answers the opaque "Can't evaluate block in IR mode",
/// which hides the construct the compiler rejected.
#[test]
fn test_plugin_engine_load_reports_a_handlers_compile_error() -> Result<()> {
    // -- Setup & Fixtures: a bare `break` outside a loop is a construct the IR
    // compiler rejects, so the handler's body never compiles.
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("mod.nu");
    std::fs::write(
        &script,
        "def plugin_manifest [] {\n    { name: 'broken', version: '0.1.0', capabilities: [], tools: [] }\n}\n\ndef on_agent_started [context] {\n    break\n}\n",
    )?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let loaded = engine.declarations(&script);

    // -- Check
    let Err(EngineError::Compile(error)) = loaded else {
        return Err(format!(
            "a handler the compiler rejects must fail the load with the compiler's message, not defer to the eval: {loaded:?}"
        )
        .into());
    };
    assert_eq!(
        error.to_string(),
        "'break' can only be used inside a loop",
        "the load error must be the compiler's own message"
    );
    Ok(())
}

/// A handler that calls an external binary compiles: the engine registers
/// `run-external`, which is the Decl the IR compiler rewrites `^binary` into.
/// Without it the load fails with `CompileError::RunExternalNotFound`.
#[test]
fn test_plugin_engine_registers_run_external() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("mod.nu");
    std::fs::write(
        &script,
        "def plugin_manifest [] {\n    { name: 'external', version: '0.1.0', capabilities: [], tools: [] }\n}\n\ndef on_agent_started [context] {\n    ^external-binary --flag\n}\n",
    )?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let declarations = engine.declarations(&script)?;

    // -- Check
    assert!(
        declarations
            .commands
            .iter()
            .any(|command| command == "on_agent_started"),
        "the handler must load, so `^external-binary` must have compiled: {:?}",
        declarations.commands
    );
    Ok(())
}

/// `run-external` resolves a bare binary name through the session's PATH, and the
/// pipe is what turns the child's text into the eval's answer: a bare external
/// writes to the session's inherited stdout, and the eval's value stays empty.
#[cfg(unix)]
#[tokio::test]
async fn test_plugin_engine_run_external_resolves_a_bare_name() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    let host_path = std::env::var("PATH")?;

    // -- Exec
    let echoed = engine.eval_script("^echo $env.PATH | str trim").await?;

    // -- Check
    assert_eq!(
        echoed.as_str()?,
        host_path,
        "`run-external` must resolve `echo` through the seeded PATH"
    );
    Ok(())
}

/// A `mod.nu` handler's shape: a declared command that spawns a bare name through
/// `run-external` resolves it through the seeded PATH, and what the child printed
/// is the tool's answer.
#[tokio::test]
async fn test_plugin_engine_tool_handler_spawns_through_the_seeded_path() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    let host_path = std::env::var("PATH")?;
    engine
        .eval_script("def path-echo [] { ^echo $env.PATH }")
        .await?;

    // -- Exec
    let answer = engine
        .eval_tool("path-echo", serde_json::json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    let text = answer
        .as_str()
        .ok_or("the tool must answer the child's text")?;
    assert!(
        text.contains(&host_path),
        "the handler's `run-external` child must print the host PATH: {text:?}"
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
    let engine = EmbeddedEngine::new(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
    )?;
    engine.eval_script("def beat [] { 'landed' }").await?;
    flag.store(true, Ordering::Relaxed);

    // -- Exec
    let handler = engine
        .eval_tool("beat", serde_json::json!({}), EvalClass::Lifecycle)
        .await;
    let prompt = engine
        .eval_tool("beat", serde_json::json!({}), EvalClass::Prompt)
        .await;
    let tool = engine
        .eval_tool("beat", serde_json::json!({}), EvalClass::Tool)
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
    let engine = EmbeddedEngine::new(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
    )?;
    engine.eval_script("def beat [] { 'landed' }").await?;
    engine
        .eval_tool("beat", serde_json::json!({}), EvalClass::Lifecycle)
        .await?;

    // -- Exec: the flag is set AFTER a handler eval, so a handler signal left
    // behind in the state would let the tool call run through the cancel.
    flag.store(true, Ordering::Relaxed);
    let tool = engine
        .eval_tool("beat", serde_json::json!({}), EvalClass::Tool)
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

// region:    --- Test Support

/// The file the cancel test's script writes.
const WRITTEN_FILE: &str = "must-not-exist.txt";

/// Every command name the session exposes to a plugin script, as the script
/// itself asks: `scope commands` is the session's own answer, so the surface is
/// read through the engine a plugin runs in, not through a host-side probe.
///
/// The names come back as a list of strings; a name is the command as a script
/// writes it, the flags left off (`http get`).
async fn surface(engine: &EmbeddedEngine) -> Result<Vec<String>> {
    let names = engine.eval_script("scope commands | get name").await?;
    names
        .as_list()?
        .iter()
        .map(|name| Ok(name.as_str()?.to_string()))
        .collect()
}

/// A script that writes `WRITTEN_FILE` into `dir` unless the eval stops first.
fn writing_script(dir: &Path) -> String {
    format!("'' | save --force {}", dir.join(WRITTEN_FILE).display())
}

// endregion: --- Test Support

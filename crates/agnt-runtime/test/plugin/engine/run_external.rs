//! `run-external`: the one process family the engine registers, which is what
//! `^binary` compiles to, and the PATH a plugin's child resolves through.

use crate::plugin::HostServices;
use crate::plugin::engine::EvalClass;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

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
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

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
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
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
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    let host_path = std::env::var("PATH")?;
    engine
        .eval_script("def path-echo [] { ^echo $env.PATH }")
        .await?;

    // -- Exec
    let answer = engine
        .eval_command("path-echo", serde_json::json!({}), EvalClass::Tool)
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

// endregion: --- Tests

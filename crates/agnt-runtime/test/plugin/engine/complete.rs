//! The capture seam: the `complete` command on the engine surface, the record a
//! real child answers through it, and the script def that shadows it.

use nu_protocol::Signals;

use crate::plugin::HostServices;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// `^binary` compiles only when `run-external` is registered; `^binary | complete`
/// compiles only when `complete` is registered too. A plugin that captures a
/// child's streams and exit code reads the surface, so the surface must carry it.
#[tokio::test]
async fn test_plugin_engine_registers_complete() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let names = surface(&engine).await?;

    // -- Check
    assert!(
        names.iter().any(|declared| declared == "complete"),
        "`complete` must be part of the session's command surface"
    );
    Ok(())
}

/// The registered `complete` is nushell's real one: it captures the child's
/// stdout, stderr, and exit code into one record, so a plugin reads a failed
/// child's answer instead of handling its error.
#[cfg(unix)]
#[tokio::test]
async fn test_plugin_engine_complete_captures_the_child() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let clean = engine.eval_script("^echo done | complete").await?;
    let failed = engine
        .eval_script("^sh -c 'echo err >&2; exit 3' | complete")
        .await?;

    // -- Check
    let clean = clean.as_record()?;
    assert_eq!(
        clean
            .get("stdout")
            .and_then(|value| value.as_str().ok())
            .map(str::trim),
        Some("done"),
        "the captured child's stdout must come back as `stdout`"
    );
    assert_eq!(
        clean.get("exit_code").and_then(|value| value.as_int().ok()),
        Some(0),
        "a child that exits clean must answer `exit_code` 0"
    );
    let failed = failed.as_record()?;
    assert_eq!(
        failed
            .get("exit_code")
            .and_then(|value| value.as_int().ok()),
        Some(3),
        "a child that fails must answer its own exit code, not an error"
    );
    assert!(
        failed
            .get("stderr")
            .and_then(|value| value.as_str().ok())
            .is_some_and(|stderr| stderr.contains("err")),
        "the captured child's stderr must come back as `stderr`"
    );
    Ok(())
}

/// The surface is a default, not a lock: a script's own `def` merges into the
/// session after the surface, so a plugin that defines `complete` calls its own.
#[tokio::test]
async fn test_plugin_engine_script_def_shadows_complete() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let answer = engine
        .eval_script("def complete [] { 'own' }\ncomplete")
        .await?;

    // -- Check
    assert_eq!(
        answer.as_str()?,
        "own",
        "the script's own `complete` must shadow the registered one"
    );
    Ok(())
}

// region:    --- Test Support

/// Every command name the session exposes to a plugin script, as the script
/// itself asks: `scope commands` is the session's own answer, so the surface is
/// read through the engine a plugin runs in, not through a host-side probe.
async fn surface(engine: &EmbeddedEngine) -> Result<Vec<String>> {
    let names = engine.eval_script("scope commands | get name").await?;
    names
        .as_list()?
        .iter()
        .map(|name| Ok(name.as_str()?.to_string()))
        .collect()
}

// endregion: --- Test Support

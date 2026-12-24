//! The command surface the engine registers: the families a plugin script may
//! reach, the families it must never reach, and the real work those families
//! carry.

use crate::plugin::HostServices;

use super::EmbeddedEngine;
use super::engine_test_support::surface;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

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

// endregion: --- Fixtures

// region:    --- Tests

#[tokio::test]
async fn test_plugin_engine_registers_the_nushell_surface() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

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
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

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
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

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
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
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

// endregion: --- Tests

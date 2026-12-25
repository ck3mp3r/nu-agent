//! The host env a plugin session starts with: the handover that copies the whole
//! process environment, the `PWD` the cwd argument keeps, the lossy read of a
//! value that is not valid UTF-8, and the one-way copy that leaves the host
//! process untouched.

use std::ffi::{OsStr, OsString};

use nu_protocol::Value;

use crate::plugin::HostServices;

use super::{EmbeddedEngine, EvalClass};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The probe names this module sets in the process env. Each name belongs to one
/// test, so no test reads a value another test wrote.
const PROBE: &str = "NU_AGENT_PLUGIN_ENV_PROBE";
const ABSENT: &str = "NU_AGENT_PLUGIN_ENV_ABSENT";
const BYTES: &str = "NU_AGENT_PLUGIN_ENV_BYTES";
const MUTATED: &str = "NU_AGENT_PLUGIN_ENV_MUTATED";
const MARKER: &str = "NU_AGENT_PLUGIN_ENV_MARKER";

/// The session's env carries every variable the host process names, not only the
/// `PATH` and `HOME` a child needs: a plugin's guard keys on the markers the host
/// shell exports (`HERDR_PANE_ID`, `REX_BLOCK`), and a marker the session never
/// receives is a guard that silently no-ops.
#[tokio::test]
async fn test_plugin_engine_hands_over_the_host_env() -> Result<()> {
    // -- Setup & Fixtures
    let _probe = EnvGuard::set(PROBE, "handed-over");
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let read = engine.eval_script(&format!("$env.{PROBE}?")).await?;

    // -- Check
    assert_eq!(
        read.as_str()?,
        "handed-over",
        "the session must answer the host's value for a variable the host names"
    );
    Ok(())
}

/// A variable the host does not name stays unset in the session: the handover
/// copies what exists, it does not invent a name.
#[tokio::test]
async fn test_plugin_engine_leaves_an_unnamed_var_unset() -> Result<()> {
    // -- Setup & Fixtures: the guard removes the name, so the host names it not.
    let _absent = EnvGuard::remove(ABSENT);
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let read = engine.eval_script(&format!("$env.{ABSENT}?")).await?;

    // -- Check
    assert!(
        matches!(read, Value::Nothing { .. }),
        "a host that names no {ABSENT} must seed none: {read:?}"
    );
    Ok(())
}

/// The cwd argument wins over the host's own `PWD`: `$env.PWD` is what every
/// cwd-relative command resolves against, so it is the session's working
/// directory, never the directory the host process started in.
#[tokio::test]
async fn test_plugin_engine_keeps_the_cwd_as_pwd() -> Result<()> {
    // -- Setup & Fixtures: the host names a PWD that is not the session's cwd.
    let host_dir = tempfile::tempdir()?;
    let _pwd = EnvGuard::set("PWD", host_dir.path());
    let session_dir = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(session_dir.path(), HostServices::default())?;

    // -- Exec
    let read = engine.eval_script("$env.PWD?").await?;

    // -- Check
    assert_eq!(
        read.as_str()?,
        session_dir.path().to_string_lossy().to_string(),
        "`$env.PWD` must be the cwd argument, not the host's own PWD"
    );
    Ok(())
}

/// The state carries the same `PWD` the stack does: a const-evaluated path command
/// reads the working directory from the `EngineState` alone, exactly as the
/// `http` family does at call time, so a state with no `PWD` fails at parse time
/// with `$env.PWD not found` however the stack is seeded.
#[tokio::test]
async fn test_plugin_engine_seeds_the_state_cwd() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    std::fs::write(temp.path().join("probe.txt"), "probe")?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let read = engine
        .eval_script("const probe = ('probe.txt' | path exists)\n$probe")
        .await?;

    // -- Check
    assert!(
        read.as_bool()?,
        "a const `path exists` must resolve the state's PWD to the cwd argument: {read:?}"
    );
    Ok(())
}

/// A value that is not valid UTF-8 is read lossily, never dropped and never a
/// panic: `std::env::vars()` panics on such a pair, which is why the handover
/// walks `vars_os()`.
#[cfg(unix)]
#[tokio::test]
async fn test_plugin_engine_lossifies_a_value_that_is_not_utf8() -> Result<()> {
    // -- Setup & Fixtures
    use std::os::unix::ffi::OsStringExt;

    let _probe = EnvGuard::set(BYTES, OsString::from_vec(vec![b'p', 0x80, b'e']));
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let read = engine.eval_script(&format!("$env.{BYTES}?")).await?;

    // -- Check
    assert_eq!(
        read.as_str()?,
        "p\u{fffd}e",
        "a value that is not valid UTF-8 must be lossified, not dropped"
    );
    Ok(())
}

/// The handover is one way: a plugin's `$env` write lands in the session's own
/// stack, so the host process environment reads back unchanged.
#[tokio::test]
async fn test_plugin_engine_leaves_the_host_env_untouched() -> Result<()> {
    // -- Setup & Fixtures
    let _probe = EnvGuard::set(MUTATED, "host");
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    engine
        .eval_script(&format!("$env.{MUTATED} = 'plugin'"))
        .await?;

    // -- Check
    assert_eq!(
        engine
            .eval_script(&format!("$env.{MUTATED}?"))
            .await?
            .as_str()?,
        "plugin",
        "the write must land in the session's own stack"
    );
    assert_eq!(
        std::env::var(MUTATED)?,
        "host",
        "a plugin's `$env` write must not reach the host process"
    );
    Ok(())
}

/// A handler's shape: a declared command guards on a host marker the way a pane
/// report does, and answers when the marker is set instead of returning early.
#[tokio::test]
async fn test_plugin_engine_handler_answers_on_a_host_marker() -> Result<()> {
    // -- Setup & Fixtures
    let _marker = EnvGuard::set(MARKER, "pane-7");
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    engine
        .eval_script(&format!(
            "def pane-report [] {{\n    if $env.{MARKER}? == null {{ null }} else {{ $env.{MARKER} }}\n}}"
        ))
        .await?;

    // -- Exec
    let answer = engine
        .eval_command("pane-report", serde_json::json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer.as_str(),
        Some("pane-7"),
        "a handler that guards on a host marker must see it and answer"
    );
    Ok(())
}

/// The session's env carries the host's PATH: `run-external` builds a child's
/// environment from the session's env alone, so a session with no PATH cannot
/// resolve a bare binary name in the child it spawns.
#[tokio::test]
async fn test_plugin_engine_seeds_the_host_path() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec & Check
    assert_seeded(&engine, "PATH").await
}

/// The session's env carries the host's HOME, so a plugin reads the same home
/// directory the host's own process does.
#[tokio::test]
async fn test_plugin_engine_seeds_the_host_home() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec & Check
    assert_seeded(&engine, "HOME").await
}

/// The session's env is its own: a script that writes `$env` lands on the
/// session's stack, and the host process environment never gains it.
#[tokio::test]
async fn test_plugin_engine_env_writes_stay_in_the_session() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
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

// region:    --- Test Support

/// Assert the session's `$env.<name>?` mirrors the host's own value: the host's
/// string when the host names the variable, absent when it does not.
async fn assert_seeded(engine: &EmbeddedEngine, name: &str) -> Result<()> {
    let read = engine.eval_script(&format!("$env.{name}?")).await?;
    match std::env::var(name) {
        Ok(host) => assert_eq!(
            read.as_str()?,
            host,
            "`$env.{name}` must be the host's own string"
        ),
        Err(_) => assert!(
            matches!(read, Value::Nothing { .. }),
            "a host that names no {name} must seed none: {read:?}"
        ),
    }
    Ok(())
}

/// Holds one process environment variable at a chosen value for the lifetime of
/// the guard, and restores the host's own value on drop.
struct EnvGuard {
    name: &'static str,
    previous: Option<OsString>,
}

impl EnvGuard {
    fn set(name: &'static str, value: impl AsRef<OsStr>) -> Self {
        let guard = Self::take(name);
        // SAFETY: see `EnvGuard::take`.
        unsafe { std::env::set_var(name, value) };
        guard
    }

    fn remove(name: &'static str) -> Self {
        let guard = Self::take(name);
        // SAFETY: see `EnvGuard::take`.
        unsafe { std::env::remove_var(name) };
        guard
    }

    /// Remember the host's own value before the caller changes it.
    ///
    /// SAFETY: mutating the environment is unsafe because a concurrent reader of
    /// it is undefined behavior. Under nextest every test runs in its own
    /// process, so the mutation is isolated by construction. Under plain `cargo
    /// test` the tests share one process: every probe name here is unique to one
    /// test, so no other test reads the name this guard mutates.
    fn take(name: &'static str) -> Self {
        Self {
            name,
            previous: std::env::var_os(name),
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            // SAFETY: see `EnvGuard::take`.
            Some(previous) => unsafe { std::env::set_var(self.name, previous) },
            // SAFETY: see `EnvGuard::take`.
            None => unsafe { std::env::remove_var(self.name) },
        }
    }
}

// endregion: --- Test Support

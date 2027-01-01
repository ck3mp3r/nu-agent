//! The Nushell teams plugin's multiplexer port: the composition root resolves it
//! once, when the plugin loads, and a later evaluation in the same session reads
//! the port that load left on the session's stack.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::plugin::HostServices;
use crate::plugin::declaration::DeclarationSource;

use super::{EmbeddedEngine, EvalClass};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN the plugin loads in a herdr pane and one handler runs, THEN the state
/// SHALL land in the file the load-time port names; and WHEN a second handler
/// runs on the same session afterwards, THEN that write SHALL land in the same
/// file: the port the `export-env` block set outlives the eval that set it.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_nu_teams_port_persists_across_evals() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let _socket = EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-teams.sock");
    let _session = EnvGuard::set("HERDR_SESSION", "session-p");
    let _pane = EnvGuard::set("HERDR_PANE_ID", "pane-p");
    let _workspace = EnvGuard::set("HERDR_WORKSPACE_ID", "w1");
    let _block = EnvGuard::remove("REX_BLOCK");
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    engine.declare(&script())?;
    let file = cache
        .join("nu-agent")
        .join("teams")
        .join("session-p:pane-p.json");

    // -- Exec
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(Some("maker"), None) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let started = read_state(&file)?;
    engine
        .eval_command(
            "on_agent_switched",
            json!({ "context": context_record(Some("coder"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let switched = read_state(&file)?;

    // -- Check
    assert_eq!(
        started["agent"],
        json!("maker"),
        "the first handler writes the pane file the load-time port names"
    );
    assert_eq!(
        switched["agent"],
        json!("coder"),
        "the port the load left on the stack is still there for the later eval"
    );
    assert_eq!(switched["model"], json!("gpt-5"));
    Ok(())
}

/// WHEN the plugin loads in a rex block and one handler runs, THEN the state SHALL
/// land in the file the load-time rex port names — `rex:<block>` — and a second
/// handler on the same session SHALL write that same file.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_nu_teams_rex_port_persists_across_evals() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let _socket = EnvGuard::remove("HERDR_SOCKET_PATH");
    let _session = EnvGuard::remove("HERDR_SESSION");
    let _pane = EnvGuard::remove("HERDR_PANE_ID");
    let _workspace = EnvGuard::remove("HERDR_WORKSPACE_ID");
    let _block = EnvGuard::set("REX_BLOCK", "blk-1");
    let _rex = RexStub::new(&temp)?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    engine.declare(&script())?;
    let file = cache.join("nu-agent").join("teams").join("rex:blk-1.json");

    // -- Exec
    engine
        .eval_command(
            "on_agent_started",
            json!({ "context": context_record(Some("maker"), None) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let started = read_state(&file)?;
    engine
        .eval_command(
            "on_agent_switched",
            json!({ "context": context_record(Some("coder"), Some("gpt-5")) }),
            EvalClass::Lifecycle,
        )
        .await?;
    let switched = read_state(&file)?;

    // -- Check
    assert_eq!(
        started["agent"],
        json!("maker"),
        "the first handler writes the rex pane file the load-time port names"
    );
    assert_eq!(
        switched["agent"],
        json!("coder"),
        "the rex port the load left on the stack outlives the eval that ran first"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Fixtures

/// The shipped Nushell teams plugin's entry script.
fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/nu/teams/mod.nu")
}

/// The context record a lifecycle handler receives, carrying `agent` and `model`
/// as the producer hands an absent identity over: JSON null.
fn context_record(agent: Option<&str>, model: Option<&str>) -> Value {
    json!({
        "cwd": "/work",
        "prompt": "",
        "agent": agent,
        "model": model,
        "session_id": "session-1",
        "timestamp": "2026-12-26T00:00:00Z",
        "payload": Value::Null,
    })
}

/// The state file at `path`, parsed as JSON.
fn read_state(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

// endregion: --- Fixtures

// region:    --- Test Support

/// A rex binary on the path that answers the block inspection the rex port reads
/// its session off when the port is built.
#[cfg(unix)]
struct RexStub {
    _path: EnvGuard,
}

#[cfg(unix)]
impl RexStub {
    fn new(temp: &tempfile::TempDir) -> Result<Self> {
        use std::os::unix::fs::PermissionsExt;

        let root = temp.path().join("rex-bin");
        std::fs::create_dir_all(&root)?;
        let bin = root.join("rex");
        std::fs::write(&bin, "#!/bin/sh\nprintf 'session: sess-1\\n'\n")?;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755))?;
        let path = match std::env::var_os("PATH") {
            Some(previous) => format!("{}:{}", root.display(), previous.to_string_lossy()),
            None => root.display().to_string(),
        };
        Ok(Self {
            _path: EnvGuard::set("PATH", path),
        })
    }
}

/// Holds one process environment variable at a chosen value for the lifetime of
/// the guard, and restores the host's own value on drop.
///
/// The plugin's load reads the multiplexer markers and the cache root out of the
/// session's env, which the engine seeds from the host process environment.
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
    /// test` this is the one guarded test, which is `#[serial]`.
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

//! Shared fixtures for the terminal-report parity tests: the two plugin scripts,
//! the herdr stub that records the argv of every call, and the environment guard
//! that holds the markers the plugin guards on.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::plugin::events::{
    LifecycleContext, LifecycleEvent, LifecycleHandlers, ScriptLifecycleHandler,
};

use super::super::support::{Result, declared, engine};

// region:    --- Constants

/// Every lifecycle event the plugin declares a handler for, in manifest order.
const LIFECYCLE_EVENTS: [LifecycleEvent; 11] = [
    LifecycleEvent::AgentStarted,
    LifecycleEvent::TurnStarted,
    LifecycleEvent::TurnCompleted,
    LifecycleEvent::AgentStopped,
    LifecycleEvent::PermissionRequested,
    LifecycleEvent::PermissionDecisionTimedOut,
    LifecycleEvent::PermissionDecisionSubmitted,
    LifecycleEvent::PermissionRequestCancelled,
    LifecycleEvent::PermissionAutoResolved,
    LifecycleEvent::PermissionDecisionIgnored,
    LifecycleEvent::AgentSwitched,
];

/// The marker herdr exports into the shell it runs the agent in.
const PANE: &str = "HERDR_PANE_ID";
/// The marker that tells the herdr report where the binary is.
const BIN: &str = "HERDR_BIN_PATH";
/// The marker Rex exports into the shell it runs the agent in.
const REX: &str = "REX_BLOCK";

// endregion: --- Constants

// region:    --- Fixtures

/// The shipped plugin directory, from the workspace root this crate sits two levels
/// below.
fn plugins_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join("plugins")
}

/// The Lua entry script the plugin-lua backend loads.
pub(super) fn lua_script() -> PathBuf {
    plugins_dir().join("lua/terminal-report/init.lua")
}

/// The Nushell script the Lua port mirrors.
fn nu_script() -> PathBuf {
    plugins_dir().join("nu/terminal-report/mod.nu")
}

/// The capability names the plugin's manifest declares, in order.
pub(super) fn declared_capabilities(manifest: &Value) -> Result<Vec<String>> {
    let declared = manifest["capabilities"]
        .as_array()
        .ok_or_else(|| format!("the manifest must declare a capability list, got {manifest}"))?;
    declared
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("a capability must be a name, got {value}").into())
        })
        .collect()
}

/// The capabilities the Nushell twin declares: the quoted names of its
/// `plugin_manifest` record, read from the script the Lua port mirrors.
pub(super) fn nushell_capabilities() -> Result<Vec<String>> {
    let text = std::fs::read_to_string(nu_script())?;
    Ok(text
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|token| token.starts_with("on_"))
        .map(str::to_string)
        .collect())
}

/// A session whose herdr binary is a stub, so the test reads the argv the plugin
/// built; the markers live only for the guard's lifetime.
#[cfg(unix)]
pub(super) struct Session {
    temp: tempfile::TempDir,
    log: PathBuf,
    _pane: EnvGuard,
    _bin: EnvGuard,
    _rex: EnvGuard,
}

#[cfg(unix)]
impl Session {
    /// A session with `pane` in the pane marker, or none when it is `None`.
    pub(super) fn with_stub(pane: Option<&str>) -> Result<Self> {
        Self::with(pane, herdr_stub)
    }

    /// A session whose stub drops a report whose sequence is not higher than the
    /// last one it accepted from the same source, as herdr drops a stale report.
    pub(super) fn with_monotonic_stub(pane: Option<&str>) -> Result<Self> {
        Self::with(pane, monotonic_stub)
    }

    /// A session over a scratch directory whose herdr binary `stub` writes.
    fn with(
        pane: Option<&str>,
        stub: fn(&tempfile::TempDir, &Path) -> Result<PathBuf>,
    ) -> Result<Self> {
        let temp = tempfile::tempdir()?;
        let log = temp.path().join("herdr.log");
        let stub = stub(&temp, &log)?;
        let pane = match pane {
            Some(pane) => EnvGuard::set(PANE, pane),
            None => EnvGuard::remove(PANE),
        };
        Ok(Self {
            _pane: pane,
            _bin: EnvGuard::set(BIN, stub),
            _rex: EnvGuard::remove(REX),
            temp,
            log,
        })
    }

    /// The plugin's lifecycle handlers, declared on an engine over the scratch
    /// directory.
    pub(super) fn handlers(&self) -> Result<LifecycleHandlers<ScriptLifecycleHandler>> {
        let one = handler(&self.temp)?;
        Ok(LifecycleHandlers::new(
            LIFECYCLE_EVENTS
                .into_iter()
                .map(|event| (event, one.clone())),
        ))
    }

    /// The argv of the one call the stub recorded.
    pub(super) fn report(&self) -> Result<Vec<String>> {
        let mut seen = invocations(&self.log)?.into_iter();
        let argv = seen.next().ok_or("the handler must call herdr")?;
        if seen.next().is_some() {
            return Err("the handler must call herdr once per event".into());
        }
        Ok(argv)
    }

    /// The argv of every call the stub recorded, in the order they arrived.
    pub(super) fn reports(&self) -> Result<Vec<Vec<String>>> {
        invocations(&self.log)
    }

    /// The raw text of the stub's log.
    pub(super) fn log_text(&self) -> Result<String> {
        Ok(std::fs::read_to_string(&self.log)?)
    }

    /// Whether the stub recorded no call at all.
    pub(super) fn reported_nothing(&self) -> Result<bool> {
        Ok(invocations(&self.log)?.is_empty())
    }
}

/// The pane marker set for one session that runs no stub.
#[cfg(unix)]
pub(super) fn pane_marker(pane: &str) -> EnvGuard {
    EnvGuard::set(PANE, pane)
}

/// The binary marker pointing at a path that holds no herdr.
#[cfg(unix)]
pub(super) fn missing_binary(temp: &tempfile::TempDir) -> EnvGuard {
    EnvGuard::set(BIN, temp.path().join("there-is-no-herdr"))
}

/// The Rex marker absent, so the report reaches no terminal.
#[cfg(unix)]
pub(super) fn rex_absent() -> EnvGuard {
    EnvGuard::remove(REX)
}

/// Write a herdr stub that appends the argv of every call to `log`, and answer
/// its path.
#[cfg(unix)]
fn herdr_stub(temp: &tempfile::TempDir, log: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let path = temp.path().join("herdr-stub");
    let source = format!(
        "#!/bin/sh\n{{ for arg in \"$@\"; do printf '<%s>' \"$arg\"; done; printf '\\n'; }} >> '{}'\n",
        log.display()
    );
    std::fs::write(&path, source)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    Ok(path)
}

/// Write a herdr stub that records the argv of every call to `log`, and appends
/// a `DROPPED` line when a call's sequence is not higher than the last one it
/// accepted from the same source. Answers its path.
#[cfg(unix)]
fn monotonic_stub(temp: &tempfile::TempDir, log: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let path = temp.path().join("herdr-stub");
    let source = format!(
        r#"#!/bin/sh
log='{log}'
state='{state}'
line=''
source=''
seq=''
while [ "$#" -gt 0 ]; do
    line="$line<$1>"
    case "$1" in
        --source) shift; source="$1"; line="$line<$1>" ;;
        --seq) shift; seq="$1"; line="$line<$1>" ;;
    esac
    shift
done
printf '%s\n' "$line" >> "$log"
last=''
if [ -f "$state/$source" ]; then
    last=$(cat "$state/$source")
fi
if [ -n "$last" ] && [ "$seq" -le "$last" ]; then
    printf 'DROPPED <%s>\n' "$seq" >> "$log"
else
    printf '%s' "$seq" > "$state/$source"
fi
"#,
        log = log.display(),
        state = temp.path().display(),
    );
    std::fs::write(&path, source)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    Ok(path)
}

// endregion: --- Fixtures

// region:    --- Test Support

/// The argv of every invocation the stub recorded, in the order they arrived.
#[cfg(unix)]
fn invocations(log: &Path) -> Result<Vec<Vec<String>>> {
    if !log.exists() {
        return Ok(Vec::new());
    }
    Ok(std::fs::read_to_string(log)?
        .lines()
        .map(|line| {
            line.split(['<', '>'])
                .filter(|token| !token.is_empty())
                .map(str::to_string)
                .collect()
        })
        .collect())
}

/// One recorded invocation's argv, as borrowed words.
#[cfg(unix)]
pub(super) fn words(argv: &[String]) -> Vec<&str> {
    argv.iter().map(String::as_str).collect()
}

/// A context whose turn carries `prompt`.
#[cfg(unix)]
pub(super) fn turn(prompt: &str) -> LifecycleContext {
    LifecycleContext {
        prompt: prompt.to_string(),
        ..LifecycleContext::default()
    }
}

/// The plugin's one lifecycle handler over a scratch directory of its own.
#[cfg(unix)]
pub(super) fn handler(temp: &tempfile::TempDir) -> Result<ScriptLifecycleHandler> {
    Ok(ScriptLifecycleHandler {
        plugin: "terminal-report".to_string(),
        engine: declared(engine(temp.path())?, &lua_script())?,
        timeout: Duration::from_secs(5),
    })
}

/// Holds one process environment variable at a chosen value for the lifetime of
/// the guard, and restores the host's own value on drop.
#[cfg(unix)]
pub(super) struct EnvGuard {
    name: &'static str,
    previous: Option<OsString>,
}

#[cfg(unix)]
impl EnvGuard {
    fn set(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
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
    /// test` the tests share one process: these three names are this module's
    /// own, and the tests that change them are `#[serial]`.
    fn take(name: &'static str) -> Self {
        Self {
            name,
            previous: std::env::var_os(name),
        }
    }
}

#[cfg(unix)]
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

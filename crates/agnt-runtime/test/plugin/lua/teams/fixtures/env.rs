//! The process environment the state path's ladder and the herdr binary are read
//! from, held at a test's own values for the guards' life.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::super::support::Result;
use super::paths::{cache_file, write_state};

// region:    --- EnvGuard

/// Holds one process environment variable at a chosen value for the lifetime of
/// the guard, and restores the host's own value on drop.
///
/// The state path's ladder is read inside the exec'd sh script, which inherits
/// the process environment; the guard sets the value the script sees.
#[cfg(unix)]
pub(crate) struct EnvGuard {
    name: &'static str,
    previous: Option<std::ffi::OsString>,
}

#[cfg(unix)]
impl EnvGuard {
    /// Set `name` to `value` for the guard's life.
    pub(crate) fn set(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let guard = Self::take(name);
        // SAFETY: nextest runs each test in its own process, so the mutation is
        // isolated; under plain `cargo test` the guarded tests are `#[serial]`.
        unsafe { std::env::set_var(name, value) };
        guard
    }

    /// Take `name` out of the environment for the guard's life.
    pub(crate) fn remove(name: &'static str) -> Self {
        let guard = Self::take(name);
        // SAFETY: see `EnvGuard::set`.
        unsafe { std::env::remove_var(name) };
        guard
    }

    /// Remember the host's own value before the caller changes it.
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
            // SAFETY: see `EnvGuard::set`.
            Some(previous) => unsafe { std::env::set_var(self.name, previous) },
            // SAFETY: see `EnvGuard::set`.
            None => unsafe { std::env::remove_var(self.name) },
        }
    }
}

// endregion: --- EnvGuard

// region:    --- PaneState

/// A pane's state file the ladder resolves to a scratch cache root, held for the
/// guards' life.
///
/// The ladder reads `NU_AGENT_CACHE_HOME` inside the exec'd sh script, which
/// inherits the process environment, and the herdr markers name the pane the
/// state file keys: `HERDR_SOCKET_PATH`, `HERDR_SESSION`, `HERDR_PANE_ID` and
/// `HERDR_WORKSPACE_ID`, the workspace a spawn aims its tab at.
#[cfg(unix)]
pub(crate) struct PaneState {
    file: PathBuf,
    _root: EnvGuard,
    _socket: EnvGuard,
    _session: EnvGuard,
    _pane: EnvGuard,
    _workspace: EnvGuard,
}

#[cfg(unix)]
impl PaneState {
    /// Point the cache root at `cache`, with `session` and `pane` as the pane
    /// key, and answer the state file that resolves to.
    pub(crate) fn under(cache: &Path, session: &'static str, pane: &'static str) -> Self {
        Self {
            file: cache_file(cache, session, pane),
            _root: EnvGuard::set("NU_AGENT_CACHE_HOME", cache),
            _socket: EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr-pane.sock"),
            _session: EnvGuard::set("HERDR_SESSION", session),
            _pane: EnvGuard::set("HERDR_PANE_ID", pane),
            _workspace: EnvGuard::set("HERDR_WORKSPACE_ID", "ws-1"),
        }
    }

    /// Write `record` as the pane's state file, as the plugin's own write leaves
    /// it.
    pub(crate) fn seed(&self, record: &Value) -> Result<()> {
        write_state(&self.file, record)
    }
}

// endregion: --- PaneState

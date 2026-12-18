//! The probes backend selection runs, and the environment mapping that elects
//! which chain to run.

// region:    --- Modules

use std::path::Path;
use std::time::Duration;

use crate::config::file_backend::FileBackend;
use crate::config::keychain_backend::{KEYCHAIN_PROBE_TIMEOUT_SECS, KeychainBackend};
use crate::utils::env_map::EnvMap;

use super::error::VaultError;

// endregion: --- Modules

// region:    --- Constants

/// Environment variable that overrides the vault backend selection.
const BACKEND_ENV: &str = "AGENT_VAULT_BACKEND";

// endregion: --- Constants

// region:    --- Types

/// The probes backend selection runs, injected so tests touch no OS keychain
/// and no real secrets file.
///
/// Each probe is a type parameter, so a probe is called without being boxed:
/// production runs the two function items [`Default`] names, and a test names
/// the closure or the struct it wants to observe. `K` answers the OS keychain
/// backend or why it is unavailable, `F` answers the file backend at the
/// secrets path it is given.
///
/// Production takes [`Default`]: the keychain probe bounded by
/// `KEYCHAIN_PROBE_TIMEOUT_SECS`, then the file probe at the resolved secrets
/// path.
pub struct VaultProbes<
    K = fn() -> Result<KeychainBackend, VaultError>,
    F = fn(&Path) -> Result<FileBackend, VaultError>,
> {
    /// How long the keychain probe may run before selection gives up.
    pub(super) keychain_deadline: Duration,
    /// Probes the OS keychain.
    pub(super) keychain: K,
    /// Probes the file backend at the secrets path it is given.
    pub(super) file: F,
}

impl Default for VaultProbes {
    fn default() -> Self {
        Self {
            keychain_deadline: Duration::from_secs(KEYCHAIN_PROBE_TIMEOUT_SECS),
            keychain: KeychainBackend::probe,
            file: FileBackend::probe,
        }
    }
}

// endregion: --- Types

// region:    --- Support

/// Which backend the environment requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BackendChoice {
    /// Probe keychain, then file, then env-only.
    Auto,
    /// Probe the file backend, then fall back to env-only.
    File,
    /// Use the env-only backend without probing.
    EnvOnly,
}

/// Map `AGENT_VAULT_BACKEND` to a backend choice. Pure — no probing.
///
/// `keychain` and `auto` share the auto chain: keychain, then file, then
/// env-only. An unknown value logs a warning and keeps the auto chain.
///
/// An unset `AGENT_VAULT_BACKEND` keeps the auto chain. An explicit value
/// always wins.
pub(super) fn backend_choice(env: &EnvMap) -> BackendChoice {
    match env.get(BACKEND_ENV).map(String::as_str) {
        Some("env") => BackendChoice::EnvOnly,
        Some("file") => BackendChoice::File,
        Some("keychain") | Some("auto") => BackendChoice::Auto,
        Some(other) => {
            log::warn!("Unknown {BACKEND_ENV} value '{other}' — using auto detection");
            BackendChoice::Auto
        }
        None => BackendChoice::Auto,
    }
}

// endregion: --- Support

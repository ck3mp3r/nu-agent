//! Vault — the single interface for secret storage and retrieval.
//!
//! Every consumer (provider auth commands, MCP auth commands, the config
//! resolver, and the MCP runtime) interacts with secrets through [`Vault`].
//! The storage backend is selected once at startup by [`Vault::auto_select`]
//! and dispatched statically through the [`VaultBackend`] generic: `Vault<B>`
//! is monomorphized per backend, and tests inject a mock by naming it.
//!
//! The module is split by cohesion: `error.rs` holds the failure type,
//! `backend.rs` the backend contract and the kinds that implement it,
//! `selection.rs` the probes selection runs, `provider.rs` and `mcp.rs` the two
//! secret categories, and `rmcp_adapters.rs` the adapters rmcp drives.

// region:    --- Modules

mod backend;
mod error;
mod mcp;
mod provider;
mod rmcp_adapters;
mod selection;

pub use backend::{BackendKind, EnvOnlyBackend, VaultBackend, VaultBackendKind};
pub use error::VaultError;
pub use provider::{Credential, CredentialType, ProviderEntry};
pub use rmcp_adapters::{VaultCredentialStore, VaultStateStore};
pub use selection::VaultProbes;

use std::path::Path;

use crate::utils::env_map::EnvMap;

use super::file_backend::FileBackend;
use super::keychain_backend::KeychainBackend;

use selection::{BackendChoice, backend_choice};

// endregion: --- Modules

// region:    --- Constants

/// Prefix marking a value as a vault reference rather than a literal secret.
const STORE_PREFIX: &str = "store:";

// endregion: --- Constants

// region:    --- Types

// -- Vault

/// The single point of interaction with secret storage and retrieval.
///
/// Owns a [`VaultBackend`] backend and exposes typed methods for each secret
/// category. Consumers never touch a backend directly.
///
/// The backend is a compile-time parameter: production runs the default
/// `Vault<VaultBackendKind>`; tests inject a mock by naming it.
#[derive(Debug)]
pub struct Vault<B: VaultBackend = VaultBackendKind> {
    backend: B,
}

/// Two vaults are equal when they use the same backend variant.
///
/// The comparison never inspects stored values — only the backend kind — so it
/// is safe to derive `PartialEq` for configuration comparison.
impl<B: VaultBackend> PartialEq for Vault<B> {
    fn eq(&self, other: &Self) -> bool {
        self.backend.kind() == other.backend.kind()
    }
}

// endregion: --- Types

// region:    --- Vault Impl

/// Runtime-selected vault: the production instantiation.
impl Vault<VaultBackendKind> {
    // --- Construction ---

    /// Select a backend from `env`, probing keychain, then file, then env-only.
    ///
    /// `AGENT_VAULT_BACKEND` chooses the chain: `env` selects the env-only
    /// backend without probing, `file` probes the file backend only, and
    /// `keychain` or `auto` run the full chain.
    ///
    /// `secrets_path` is the resolved secrets file
    /// ([`Paths::secrets_path`](crate::config::Paths::secrets_path)); the file
    /// probe writes exactly there. `probes` supplies the probes: production
    /// passes [`VaultProbes::default`], tests inject fakes.
    ///
    /// # Errors
    /// - [`VaultError::BackendUnavailable`] when the keychain probe fails with
    ///   anything other than [`VaultError::NoBackend`], the probe exceeding its
    ///   bound included
    pub fn auto_select<K, F>(
        env: &EnvMap,
        secrets_path: &Path,
        probes: VaultProbes<K, F>,
    ) -> Result<Self, VaultError>
    where
        K: FnOnce() -> Result<KeychainBackend, VaultError> + Send + 'static,
        F: FnOnce(&Path) -> Result<FileBackend, VaultError>,
    {
        let VaultProbes {
            keychain_deadline,
            keychain,
            file,
        } = probes;
        let backend = match backend_choice(env) {
            BackendChoice::EnvOnly => VaultBackendKind::EnvOnly(EnvOnlyBackend),
            BackendChoice::File => match file(secrets_path) {
                Ok(backend) => VaultBackendKind::File(backend),
                Err(e) => {
                    log::warn!("File vault backend unavailable ({e}) — falling back to env-only");
                    VaultBackendKind::EnvOnly(EnvOnlyBackend)
                }
            },
            BackendChoice::Auto => {
                match KeychainBackend::bounded_probe(keychain_deadline, keychain) {
                    Ok(keychain) => VaultBackendKind::Keychain(keychain),
                    // No credential store at all — the designed container fallback.
                    Err(VaultError::NoBackend) => match file(secrets_path) {
                        Ok(backend) => VaultBackendKind::File(backend),
                        Err(_) => VaultBackendKind::EnvOnly(EnvOnlyBackend),
                    },
                    // Already carries the probe's own remedy text; wrapping repeats the prefix.
                    Err(e @ VaultError::BackendUnavailable(_)) => return Err(e),
                    Err(e) => return Err(VaultError::BackendUnavailable(e.to_string())),
                }
            }
        };
        Ok(Self::new(backend))
    }

    /// Construct an env-only vault. All lookups return `None`.
    pub fn env_only() -> Self {
        Self::new(VaultBackendKind::EnvOnly(EnvOnlyBackend))
    }
}

/// Backend-agnostic vault: every instantiation shares these methods.
impl<B: VaultBackend> Vault<B> {
    /// Construct a vault with a specific backend.
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    // --- Accessors ---

    /// Borrow the selected backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }
}

// endregion: --- Vault Impl

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/config/vault/support.rs"]
mod vault_test_support;

#[cfg(test)]
#[path = "../../../test/config/vault/selection.rs"]
mod vault_selection_test;

#[cfg(test)]
#[path = "../../../test/config/vault/errors.rs"]
mod vault_errors_test;

#[cfg(test)]
#[path = "../../../test/config/vault/env_only.rs"]
mod vault_env_only_test;

#[cfg(test)]
#[path = "../../../test/config/vault/store.rs"]
mod vault_store_test;

#[cfg(test)]
#[path = "../../../test/config/vault/mcp.rs"]
mod vault_mcp_test;

#[cfg(test)]
#[path = "../../../test/config/vault/rmcp_adapters.rs"]
mod vault_rmcp_test;

#[cfg(test)]
#[path = "../../../test/config/vault_mock.rs"]
mod vault_mock_test;

#[cfg(test)]
#[path = "../../../test/config/vault_probe.rs"]
mod vault_probe_test;

// endregion: --- Tests

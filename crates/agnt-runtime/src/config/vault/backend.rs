//! The backend contract and the runtime selector that dispatches to one.

// region:    --- Modules

use crate::config::file_backend::FileBackend;
use crate::config::keychain_backend::KeychainBackend;

use super::error::VaultError;

// endregion: --- Modules

// region:    --- Types

// -- VaultBackendKind

/// Runtime backend selector.
///
/// A sum type that dispatches to one of three backends. It implements
/// [`VaultBackend`] through the match arms below — static, monomorphized
/// dispatch with no trait object.
#[derive(Debug)]
pub enum VaultBackendKind {
    Keychain(KeychainBackend),
    File(FileBackend),
    EnvOnly(EnvOnlyBackend),
}

/// Which backend variant a [`VaultBackendKind`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Keychain,
    File,
    EnvOnly,
}

// -- VaultBackend

/// Interface contract implemented by every storage backend.
///
/// The trait is internal to the vault module — consumers only ever see
/// [`Vault`](super::Vault).
pub trait VaultBackend: Send + Sync {
    /// Identifies the backend without exposing its internals.
    fn kind(&self) -> BackendKind;

    /// Return the stored value, or `None` when the key is absent.
    fn get(&self, key: &str) -> Result<Option<String>, VaultError>;

    /// Store a value under a key.
    fn set(&self, key: &str, value: &str) -> Result<(), VaultError>;

    /// Delete a key. Deleting an absent key is not an error.
    fn delete(&self, key: &str) -> Result<(), VaultError>;

    /// List every stored key.
    fn list(&self) -> Result<Vec<String>, VaultError>;
}

// -- EnvOnlyBackend

/// Environment-only fallback backend.
///
/// Read paths are empty: `get` always returns `None`, `list` returns empty,
/// and `delete` is a no-op. `set` fails with [`VaultError::NoBackend`] — the
/// backend cannot store anything, so a write must not report success. It is
/// the unconditional final fallback of
/// [`Vault::auto_select`](super::Vault::auto_select), for pure Docker/CI
/// environments where env vars are the only secret source.
#[derive(Debug)]
pub struct EnvOnlyBackend;

// endregion: --- Types

// region:    --- EnvOnlyBackend Impl

impl VaultBackend for EnvOnlyBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::EnvOnly
    }

    fn get(&self, _key: &str) -> Result<Option<String>, VaultError> {
        Ok(None)
    }

    fn set(&self, _key: &str, _value: &str) -> Result<(), VaultError> {
        Err(VaultError::NoBackend)
    }

    fn delete(&self, _key: &str) -> Result<(), VaultError> {
        Ok(())
    }

    fn list(&self) -> Result<Vec<String>, VaultError> {
        Ok(Vec::new())
    }
}

// endregion: --- EnvOnlyBackend Impl

// region:    --- VaultBackendKind Impl

impl VaultBackend for VaultBackendKind {
    fn kind(&self) -> BackendKind {
        match self {
            Self::Keychain(_) => BackendKind::Keychain,
            Self::File(_) => BackendKind::File,
            Self::EnvOnly(_) => BackendKind::EnvOnly,
        }
    }

    fn get(&self, key: &str) -> Result<Option<String>, VaultError> {
        match self {
            Self::Keychain(b) => b.get(key),
            Self::File(b) => b.get(key),
            Self::EnvOnly(b) => b.get(key),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), VaultError> {
        match self {
            Self::Keychain(b) => b.set(key, value),
            Self::File(b) => b.set(key, value),
            Self::EnvOnly(b) => b.set(key, value),
        }
    }

    fn delete(&self, key: &str) -> Result<(), VaultError> {
        match self {
            Self::Keychain(b) => b.delete(key),
            Self::File(b) => b.delete(key),
            Self::EnvOnly(b) => b.delete(key),
        }
    }

    fn list(&self) -> Result<Vec<String>, VaultError> {
        match self {
            Self::Keychain(b) => b.list(),
            Self::File(b) => b.list(),
            Self::EnvOnly(b) => b.list(),
        }
    }
}

// endregion: --- VaultBackendKind Impl

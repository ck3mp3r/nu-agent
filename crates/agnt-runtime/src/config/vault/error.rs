//! The vault failure type.

// region:    --- Modules

use std::path::PathBuf;

// endregion: --- Modules

// region:    --- Types

/// Errors that can occur during vault operations.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "vault file {path} carries unknown format version {version} — delete or reset the file to start fresh",
        path = path.display()
    )]
    UnknownFileVersion { path: PathBuf, version: String },
    #[error(
        "vault file {path} matches no known vault format ({shape}) — delete or reset the file to start fresh",
        path = path.display()
    )]
    UnknownFileFormat { path: PathBuf, shape: String },
    #[error("Keychain error: {0}")]
    Keychain(String),
    #[error(
        "keychain backend unavailable: {0} — unlock the keychain, or set AGENT_VAULT_BACKEND=file to use the plaintext file backend"
    )]
    BackendUnavailable(String),
    #[error("No vault backend available")]
    NoBackend,
    #[error("No data directory found — set XDG_DATA_HOME")]
    NoDataDir,
    #[error("Key not found in vault: {0}")]
    KeyNotFound(String),
}

// endregion: --- Types

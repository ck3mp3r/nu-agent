//! Plaintext-file backend for the [`Vault`](super::vault::Vault).
//!
//! Stores `key -> value` as JSON at `$XDG_DATA_HOME/{APP_DIR_NAME}/secrets.json`
//! with 0600 permissions and `fs2` file locking. `APP_DIR_NAME` is
//! `nu-agent-dev` in debug builds and `nu-agent` in release builds. The Vault
//! serializes its typed values, so this backend only ever sees strings.
//!
//! The file is a versioned record: `{"version": 1, "entries": {key: value}}`.
//! A marker-less bare `{key: value}` file is format version 1 as well, so files
//! written before the marker keep reading. Any other shape fails with an error
//! that names the file, the shape found, and the recovery step.

// region:    --- Modules

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use fs2::FileExt;
use serde::{Deserialize, Serialize};

use crate::utils::env_map::EnvMap;

use super::vault::{BackendKind, VaultBackend, VaultError};

// endregion: --- Modules

// region:    --- Constants

/// Secrets file name inside the application directory.
const SECRETS_FILE: &str = "secrets.json";

/// On-disk format version this build reads and writes.
const FILE_FORMAT_VERSION: u32 = 1;

/// Top-level key carrying the on-disk format version.
const VERSION_KEY: &str = "version";

// endregion: --- Constants

// region:    --- Types

/// Plaintext-file backend.
///
/// Used on headless Linux without a D-Bus Secret Service, or in containers
/// with a volume-mounted data directory.
#[derive(Debug)]
pub struct FileBackend {
    path: PathBuf,
}

/// Versioned on-disk record: the format marker plus the flat entry map.
///
/// A marker-less file is format version 1 and holds `entries` bare, at the top
/// level — the shape this backend wrote before the marker existed.
#[derive(Debug, Serialize, Deserialize)]
struct VersionedVault {
    version: u32,
    entries: HashMap<String, String>,
}

// endregion: --- Types

// region:    --- FileBackend Impl

impl FileBackend {
    // --- Constructors ---

    /// Construct a backend reading and writing `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Probe whether the resolved secrets file is writable.
    ///
    /// `secrets_path` is the final file path
    /// ([`Paths::secrets_path`](crate::config::Paths::secrets_path)); the parent
    /// directory is created when missing, then writability is proved by
    /// creating and dropping a probe file inside it.
    pub fn probe(secrets_path: &Path) -> Result<Self, VaultError> {
        Self::probe_in(secrets_path)
    }

    /// Probe whether `path` is writable.
    ///
    /// Creates the parent directory when missing, then proves writability by
    /// creating and dropping a probe file inside it.
    pub fn probe_in(path: &Path) -> Result<Self, VaultError> {
        let dir = path.parent().ok_or(VaultError::NoDataDir)?;
        std::fs::create_dir_all(dir).map_err(|_| VaultError::NoDataDir)?;
        tempfile::NamedTempFile::new_in(dir).map_err(|_| VaultError::NoDataDir)?;
        Ok(Self::new(path))
    }

    // --- Accessors ---

    /// Resolve `$XDG_DATA_HOME/{APP_DIR_NAME}/secrets.json` from an explicit env
    /// map.
    ///
    /// This is the test seam over the data ladder's lower two levels; a caller
    /// that holds the resolved [`Paths`](crate::config::Paths) passes
    /// [`Paths::secrets_path`](crate::config::Paths::secrets_path) instead.
    pub fn default_path_with(env: &EnvMap) -> Result<PathBuf, VaultError> {
        let dir = crate::utils::paths::data_app_dir_with(env).map_err(|_| VaultError::NoDataDir)?;
        Ok(dir.join(SECRETS_FILE))
    }

    // --- Support ---

    /// Read the map from an already-open handle. A missing or empty file reads
    /// as empty.
    fn read_map_from(
        &self,
        file: &mut std::fs::File,
    ) -> Result<HashMap<String, String>, VaultError> {
        let mut raw = String::new();
        file.read_to_string(&mut raw)?;
        Self::decode_map(&self.path, &raw)
    }

    /// Open the secrets file for update, creating it when absent.
    ///
    /// The file is created 0600 and tightened to 0600 when it already existed
    /// with looser permissions.
    fn open_for_update(&self) -> Result<std::fs::File, VaultError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .open(&self.path)?;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            Ok(file)
        }

        #[cfg(not(unix))]
        {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&self.path)?;
            Ok(file)
        }
    }

    /// Apply `mutate` to the stored map under an exclusive lock.
    ///
    /// The lock spans the whole read-modify-write cycle, so concurrent writers
    /// cannot lose each other's updates. The lock is released when `file` drops.
    fn update(&self, mutate: impl FnOnce(&mut HashMap<String, String>)) -> Result<(), VaultError> {
        let mut file = self.open_for_update()?;
        file.lock_exclusive()?;

        let mut map = self.read_map_from(&mut file)?;
        mutate(&mut map);

        let content = serde_json::to_string_pretty(&VersionedVault {
            version: FILE_FORMAT_VERSION,
            entries: map,
        })?;
        file.seek(SeekFrom::Start(0))?;
        file.set_len(0)?;
        file.write_all(content.as_bytes())?;
        file.flush()?;
        file.unlock()?;
        Ok(())
    }

    /// Read the map. A missing file reads as empty.
    fn load_map(&self) -> Result<HashMap<String, String>, VaultError> {
        match std::fs::read_to_string(&self.path) {
            Ok(raw) => Self::decode_map(&self.path, &raw),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
            Err(e) => Err(VaultError::Io(e)),
        }
    }

    /// Decode one secrets file into the flat entry map.
    ///
    /// The version marker is read first and matched against the known versions;
    /// the body is never sniffed for shape. A marker-less file is format version
    /// 1 — the bare `key -> value` map this backend wrote before the marker
    /// existed. An empty file reads as empty. Anything else fails with an error
    /// that names the file, the shape found, and the recovery step.
    fn decode_map(path: &Path, raw: &str) -> Result<HashMap<String, String>, VaultError> {
        if raw.trim().is_empty() {
            return Ok(HashMap::new());
        }

        let document: serde_json::Value = serde_json::from_str(raw)
            .map_err(|e| unknown_format(path, format!("invalid JSON: {e}")))?;

        let Some(marker) = document.get(VERSION_KEY) else {
            let shape = shape_of(&document);
            return serde_json::from_value::<HashMap<String, String>>(document)
                .map_err(|_| unknown_format(path, shape));
        };

        if marker.as_u64() != Some(u64::from(FILE_FORMAT_VERSION)) {
            return Err(VaultError::UnknownFileVersion {
                path: path.to_path_buf(),
                version: marker.to_string(),
            });
        }

        let shape = shape_of(&document);
        serde_json::from_value::<VersionedVault>(document)
            .map(|vault| vault.entries)
            .map_err(|_| unknown_format(path, shape))
    }
}

// endregion: --- FileBackend Impl

// region:    --- Support

/// Build the unknown-format error for `path`.
fn unknown_format(path: &Path, shape: String) -> VaultError {
    VaultError::UnknownFileFormat {
        path: path.to_path_buf(),
        shape,
    }
}

/// Describe a document's top-level shape without echoing any stored value.
fn shape_of(document: &serde_json::Value) -> String {
    match document {
        serde_json::Value::Object(fields) => {
            let keys = fields.keys().cloned().collect::<Vec<_>>().join(", ");
            format!("object with keys: [{keys}]")
        }
        serde_json::Value::Array(_) => "array".to_string(),
        serde_json::Value::String(_) => "string".to_string(),
        serde_json::Value::Number(_) => "number".to_string(),
        serde_json::Value::Bool(_) => "boolean".to_string(),
        serde_json::Value::Null => "null".to_string(),
    }
}

// endregion: --- Support

// region:    --- VaultBackend Impl

impl VaultBackend for FileBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::File
    }

    fn get(&self, key: &str) -> Result<Option<String>, VaultError> {
        let map = self.load_map()?;
        Ok(map.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), VaultError> {
        self.update(|map| {
            map.insert(key.to_string(), value.to_string());
        })
    }

    fn delete(&self, key: &str) -> Result<(), VaultError> {
        // Deleting an absent key is not an error.
        self.update(|map| {
            map.remove(key);
        })
    }

    fn list(&self) -> Result<Vec<String>, VaultError> {
        let map = self.load_map()?;
        Ok(map.keys().cloned().collect())
    }
}

// endregion: --- VaultBackend Impl

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/config/file_backend.rs"]
mod file_backend_test;

#[cfg(test)]
#[path = "../../test/config/file_backend/format.rs"]
mod file_backend_format_test;

// endregion: --- Tests

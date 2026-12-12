//! The primitives every filesystem operation shares: hashing, line splitting,
//! the numbered gutter, and the atomic write.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use super::types::FileMetadata;

pub fn version_token(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    let digest = hasher.finalize();

    digest
        .iter()
        .map(|byte| format!("{:02x}", byte))
        .collect::<String>()
}

/// Each line on a row of its own: its 1-based number right-aligned to the width
/// of the last number, then `": "`, then the raw line with its terminator and
/// trailing whitespace untouched. An empty slice has no row.
pub(crate) fn numbered_lines(lines: &[&str], first: usize) -> String {
    let Some(last_index) = lines.len().checked_sub(1) else {
        return String::new();
    };
    let width = (first + last_index).to_string().len();
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let number = first + index;
            format!("{number:>width$}: {line}")
        })
        .collect()
}

pub fn split_lines_preserving_terminators(content: &str) -> Vec<&str> {
    if content.is_empty() {
        return Vec::new();
    }

    content.split_inclusive('\n').collect::<Vec<_>>()
}

/// The metadata a filesystem read reports for `path`.
pub fn file_metadata(path: &Path) -> io::Result<FileMetadata> {
    let metadata = fs::metadata(path)?;
    let modified = metadata.modified()?;
    let modified_unix_seconds = modified
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);

    Ok(FileMetadata {
        size_bytes: metadata.len(),
        modified_unix_seconds,
    })
}

pub fn atomic_overwrite(path: &Path, content: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "cannot atomically overwrite path without parent directory",
        )
    })?;

    let mut temp_file = NamedTempFile::new_in(parent)?;
    temp_file.write_all(content)?;
    temp_file.flush()?;
    temp_file.as_file().sync_all()?;

    temp_file
        .persist(path)
        .map_err(|error| io::Error::new(error.error.kind(), error.error.to_string()))?;

    File::open(parent)?.sync_all()?;

    Ok(())
}

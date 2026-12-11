//! The error records the edit tool answers with.

use super::super::{ErrorRecord, ToolErrorKind};
use crate::tools::fs::core::MutateError;

/// Build the handler error for a create plan whose target file already exists.
pub(super) fn create_conflict_error(path: &str) -> ErrorRecord {
    ErrorRecord::new(
        ToolErrorKind::InvalidArgs,
        format!("edit conflict: file already exists: '{path}'"),
    )
}

/// The handler error a filesystem mutation failure becomes: the record kind,
/// and the error's own Display as the sentence. No payload rides along — the
/// sentence is the whole face the model reads.
pub(super) fn map_mutate_error(error: MutateError) -> ErrorRecord {
    let kind = match &error {
        MutateError::Io(_) => ToolErrorKind::Other,
        MutateError::MissingExpectedVersion
        | MutateError::InvalidRegexPattern { .. }
        | MutateError::InvalidLineRange { .. }
        | MutateError::RangeConflict { .. } => ToolErrorKind::InvalidArgs,
    };
    ErrorRecord::new(kind, error.to_string())
}

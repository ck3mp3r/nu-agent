//! The filesystem primitives' data types and their error.

use std::io;

use agnt_media::{MediaKind, MediaType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMetadata {
    pub size_bytes: u64,
    pub modified_unix_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReadRequest {
    /// The 1-based line number to start reading at; `None` starts at line 1.
    /// This layer treats 0 as 1; the read handler rejects 0 before it arrives.
    pub offset: Option<usize>,
    /// The most lines to read from `offset`; `None` reads to the end of file.
    pub limit: Option<usize>,
}

/// The answer to one read: a text window, an image header, or a refusal.
///
/// `kind` names which of the three it is; the fields of the other two are
/// `None`. A text answer carries the window and the token that guards it, an
/// image answer the header's pixel size, the byte length and the format, and
/// an unsupported answer the reason it is neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadResponse {
    /// What the file's bytes are: text, an image, or neither.
    pub kind: MediaKind,
    /// Text: the requested lines, each with its terminator; the whole file for
    /// a full read. `None` for an image or unsupported answer.
    pub content: Option<String>,
    /// Text: the file's total line count.
    pub total_lines: Option<usize>,
    /// Text: the 1-based line the window starts at.
    pub offset: Option<usize>,
    /// Text: the most lines the window holds.
    pub limit: Option<usize>,
    /// Text: `version_token` of `content` — the window this answer returned,
    /// never the lines outside it. A full read carries the whole file, so its
    /// token guards the whole file.
    pub version: Option<String>,
    /// Image: the pixel width the header names.
    pub width: Option<u32>,
    /// Image: the pixel height the header names.
    pub height: Option<u32>,
    /// Image: the file's byte length.
    pub bytes: Option<u64>,
    /// Image: the format the magic bytes name.
    pub media_type: Option<MediaType>,
    /// Image: the file's bytes, for the image block the answer carries.
    pub image: Option<Vec<u8>>,
    /// Unsupported: why the bytes are neither text nor a readable image.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditMatchMode {
    Literal,
    Regex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditOccurrence {
    First,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditOperation {
    pub search: String,
    pub replacement: String,
    pub match_mode: EditMatchMode,
    pub occurrence: EditOccurrence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSummary {
    pub replacements: usize,
    pub wrote: bool,
    pub changed: bool,
    pub noop: bool,
    pub conflict: bool,
    pub expected_version: String,
    pub previous_version: String,
    pub new_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditPlan {
    pub replacements: usize,
    pub would_change: bool,
    pub noop: bool,
    pub conflict: bool,
    pub expected_version: String,
    pub previous_version: String,
    pub new_version: String,
    pub previous_bytes: usize,
    pub new_bytes: usize,
    pub previous_lines: usize,
    pub new_lines: usize,
    pub previous_content: String,
    pub new_content: String,
}

/// An inclusive, 1-based line range: the window a read returned and the edit
/// replaces, line for line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum MutateError {
    #[error("missing expected_version for mutating operation")]
    MissingExpectedVersion,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("invalid regex pattern '{pattern}': {message}")]
    InvalidRegexPattern { pattern: String, message: String },
    #[error(
        "invalid line range {start}-{end}: the file has {total_lines} lines \
         (a range is 1-based and inclusive: 1 <= start <= end <= total lines)"
    )]
    InvalidLineRange {
        start: usize,
        end: usize,
        total_lines: usize,
    },
    #[error(
        "line range {start}-{end} changed since it was read \
         (expected version '{expected_version}', current '{current_version}'); \
         the current lines are:\n{numbered_lines}"
    )]
    RangeConflict {
        start: usize,
        end: usize,
        expected_version: String,
        current_version: String,
        numbered_lines: String,
    },
}

//! What a transcript is a list of.
//!
//! A transcript is items. The list is heterogeneous and the crate permits no
//! dynamic dispatch, so the kinds are an enum rather than a trait object: an entry
//! a record folded to, and — once a rule places one — a spacer between two of them.

use crate::transcript::entry::TranscriptEntry;

// region:    --- Types

/// One item of a transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TranscriptItem {
    /// A record's entry: prose, a tool call, a task line, a reasoning rail, a
    /// notice, or a banner.
    Entry(TranscriptEntry),
}

// endregion: --- Types

// region:    --- Accessors

impl TranscriptItem {
    /// The entry this item holds.
    pub(crate) fn entry(&self) -> &TranscriptEntry {
        match self {
            Self::Entry(entry) => entry,
        }
    }

    /// The entry this item holds, for an in-place update.
    pub(crate) fn entry_mut(&mut self) -> &mut TranscriptEntry {
        match self {
            Self::Entry(entry) => entry,
        }
    }
}

// endregion: --- Accessors

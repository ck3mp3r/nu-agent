//! The hydration read: the entries a session's transcript is, and the record log
//! a surface folds from them.
//!
//! Split by responsibility. [`records`] decodes the store's entries into the
//! records a live turn publishes; [`composition`] owns the record constructors
//! a decoded part is made of, and the compaction summary rig-memory spliced in.

// region:    --- Modules

mod composition;
mod records;

use std::collections::HashMap;

use rig::conversation::{Author, EntryRef};

use crate::session::tool_status::{ToolErrorKindMap, ToolStatusMap};
use crate::types::{CallId, Message};

#[cfg(test)]
pub(crate) use records::hydrate_single_message;
pub use records::hydrate_transcript_records;

// endregion: --- Modules

// region:    --- Types

/// The facts every settled call of a session carries, keyed by call: what the
/// store recorded about it, joined for the hydration.
///
/// They travel as one value because they are one question — what this call did —
/// and a call the store recorded nothing for answers nothing from each of them.
#[derive(Debug)]
pub(crate) struct CallFacts<'a> {
    /// The result text each call produced, by call.
    pub(crate) results: &'a HashMap<CallId, String>,
    /// The structural status each call settled with, by call.
    pub(crate) statuses: &'a ToolStatusMap,
    /// The failure classification each call settled with, by call.
    pub(crate) error_kinds: &'a ToolErrorKindMap,
}

/// One persisted conversation entry as hydration reads it: the message, and
/// who wrote it when the store records an author.
///
/// The author is what tells a compaction summary apart from the user's own
/// text: rig-memory splices its summary in as a user message by
/// [`rig_memory::summary_author`].
#[derive(Debug, Clone)]
pub struct StoredEntry {
    /// The persisted message.
    pub message: Message,
    /// Who wrote it, when the store records an author.
    pub author: Option<Author>,
    /// The turn that persisted it, `None` when no settled turn holds its key.
    ///
    /// The link is by rig's entry key, never by position: a compaction folds
    /// the log (the kept entries keep their keys) and a cancelled turn settles
    /// no turn row, so its delta stays unattributed instead of being guessed.
    pub turn_seq: Option<i64>,
}

// endregion: --- Types

// region:    --- Froms

impl From<Message> for StoredEntry {
    fn from(message: Message) -> Self {
        Self {
            message,
            author: None,
            turn_seq: None,
        }
    }
}

impl From<EntryRef<'_>> for StoredEntry {
    fn from(entry: EntryRef<'_>) -> Self {
        Self {
            message: entry.message.clone(),
            author: entry.author.cloned(),
            turn_seq: None,
        }
    }
}

// endregion: --- Froms

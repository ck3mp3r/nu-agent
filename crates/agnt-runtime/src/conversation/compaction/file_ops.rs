//! The files a summary lists after it, from the tool calls our own registry
//! names.
//!
//! rig-memory reads the tool names `read`, `write` and `edit` and the string
//! `path` argument of each call
//! (rig-memory-0.47.2/src/compaction/pi.rs:396-401). Our registry has no
//! `write` tool, so this module is the one place that decides which of our
//! calls name a file: the `[read-files]` and `[modified-files]` tags the next
//! summary carries follow our tool registry, not rig's guess.

use core::borrow::Borrow;
use std::collections::BTreeSet;

use rig_memory::{FileLists, SummaryState};

use crate::tools::handler::builtin_tool::BlockingTool;
use crate::tools::handler::edit::EditTool;
use crate::tools::handler::read::ReadTool;
use crate::types::Message;

// region:    --- Functions

/// The files `messages` name, on top of the lists `previous` carries: a call to
/// our `read` tool lists its `path` as read, a call to `edit` lists it as
/// modified, and a path both read and edited is listed as modified alone.
///
/// `previous` is the state of the summary this one updates, so a file an earlier
/// compaction recorded stays listed. Both lists are sorted, and a `path` that is
/// empty or spans several lines is left out, as rig's own extractor leaves it
/// out (rig-memory-0.47.2/src/compaction/pi.rs:423-425).
///
/// `messages` is the whole set a summary replaces — the history slice, a split
/// turn's earlier part, and the summary entry an earlier compaction spliced in —
/// as [`CompactionPreparation::replaces`] holds it.
///
/// [`CompactionPreparation::replaces`]: rig_memory::CompactionPreparation::replaces
pub(crate) fn file_lists(
    messages: &[impl Borrow<Message>],
    previous: Option<&SummaryState>,
) -> FileLists {
    let mut read = BTreeSet::new();
    let mut modified = BTreeSet::new();
    if let Some(previous) = previous {
        read.extend(previous.read_files.iter().cloned());
        modified.extend(previous.modified_files.iter().cloned());
    }
    for message in messages {
        let Message::Assistant(reply) = message.borrow() else {
            continue;
        };
        for call in reply.tool_calls() {
            let Some(path) = call
                .function
                .arguments
                .get("path")
                .and_then(|path| path.as_str())
                .filter(|path| is_listed(path))
            else {
                continue;
            };
            let name = call.function.name.as_str();
            if name == <ReadTool as BlockingTool>::NAME {
                read.insert(path.to_owned());
            } else if name == <EditTool as BlockingTool>::NAME {
                modified.insert(path.to_owned());
            }
        }
    }
    FileLists {
        read_files: read
            .iter()
            .filter(|path| !modified.contains(*path))
            .cloned()
            .collect(),
        modified_files: modified.into_iter().collect(),
    }
}

// endregion: --- Functions

// region:    --- Support

/// Whether `path` is listed: not empty, and not over several lines, which would
/// read back as several.
fn is_listed(path: &str) -> bool {
    !path.is_empty() && !path.contains('\n')
}

// endregion: --- Support

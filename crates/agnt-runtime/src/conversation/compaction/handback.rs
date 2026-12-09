//! The hand-back paragraph every stored summary carries.
//!
//! After the splice the summary is the first entry the model reads, and rig's
//! frame around it says what it is but not how to use it: a stale "In Progress"
//! item then reads as a live instruction and the model redoes finished work.
//! The paragraph appended here anchors the block — a checkpoint of earlier work,
//! the messages after it as the live context, and the block itself as a record.
//!
//! It rides inside rig's `<summary>` block, after the summary's own text.
//! rig-memory strips a summary's file lists from its tail and appends its own
//! after the body (`SummaryState::with_files`), so the paragraph sits between the
//! body and the lists and the next compaction's re-parse still recovers both.
//!
//! A summary model that copies those lists from its own input puts them at its
//! body's end. Appending the paragraph after them would move them off the tail,
//! where rig's strip no longer reaches them, so this module strips them first.

// region:    --- Functions

/// `summary` with the hand-back paragraph after it, once.
///
/// Applies to the summary body alone: rig's frame and file lists stay rig's.
/// Lists a model copied at the body's end go first, so rig's own tail-strip still
/// reaches the body's tail and no stale list outlives the paragraph.
/// Text that already ends in the paragraph comes back unchanged, so a `/compact`
/// update pass never stacks a second one.
pub(crate) fn apply(summary: String) -> String {
    let text = without_file_lists(summary.trim_end());
    if text.ends_with(HANDBACK) {
        return summary;
    }
    format!("{text}\n\n{HANDBACK}")
}

// endregion: --- Functions

// region:    --- Support

/// `summary` without the file lists a model copied at its end, as rig's
/// `without_file_lists` reads it: a list at the tail goes whatever tag it
/// carries and in whatever order a model wrote the two, until the tail holds
/// none.
fn without_file_lists(summary: &str) -> &str {
    let mut text = summary;
    loop {
        let end = text.trim_end();
        let tagged = ["read-files", "modified-files"]
            .into_iter()
            .find_map(|tag| {
                end.strip_suffix(&format!("</{tag}>"))?
                    .rfind(&format!("<{tag}>"))
            });
        match tagged.and_then(|at| end.get(..at)) {
            Some(before) => text = before.trim_end(),
            None => return text,
        }
    }
}

/// The paragraph: a plain separator and prose, with no `##` header to collide
/// with the summary's own sections.
const HANDBACK: &str = "---\nThis summary is a checkpoint of earlier work, written by an earlier pass of this conversation. Treat what it records as done and build on it; do not repeat work it reports complete. The messages that follow it, up to the newest user request, are the live context: continue the work from them. Read it as a record of what was done and what remains, not as a new request, and let any later message override it where the two disagree.";

// endregion: --- Support

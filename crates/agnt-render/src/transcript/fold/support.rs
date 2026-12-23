//! The fold's push, truncate, and entry vocabulary.

use agnt_kernel::PromptStamps;

use super::{FoldReport, StreamCursor, TranscriptFold, TranscriptList};
use crate::transcript::entry::{MessageEntry, NoticeEntry, TranscriptEntry};
use crate::transcript::ir::{MessageRole, NoticeKind};
use crate::transcript::renderer::ItemStatus;

// region:    --- Types

/// The prefix the fold gives a turn-level error row.
pub(super) const TURN_ERROR_PREFIX: &str = "Error: ";

// endregion: --- Types

// region:    --- Fold

impl TranscriptFold {
    /// Push `entry` and answer the position it landed on.
    pub(super) fn push<L>(&mut self, list: &mut L, entry: TranscriptEntry) -> usize
    where
        L: TranscriptList + ?Sized,
    {
        list.append(entry)
    }

    /// Push an entry a later record still owns: its rows are not final until
    /// `close` names it.
    pub(super) fn push_open<L>(&mut self, list: &mut L, entry: TranscriptEntry) -> usize
    where
        L: TranscriptList + ?Sized,
    {
        let index = self.push(list, entry);
        self.open.insert(index);
        index
    }

    /// Release `index` from the open set: a surface's frontier no longer stops at
    /// it. The set is the frontier's record, not a write lock — a gate beat that
    /// lands later still paints a settled tool row.
    pub(super) fn close(&mut self, index: usize) {
        self.open.remove(&index);
    }

    /// Push one notice row.
    pub(super) fn push_notice<L>(&mut self, list: &mut L, text: String) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        self.push(
            list,
            TranscriptEntry::Notice(NoticeEntry {
                kind: NoticeKind::System,
                text,
            }),
        );
        FoldReport::PUSHED
    }

    /// Push one prose entry, carrying the stamps it was handed verbatim.
    pub(super) fn push_message<L>(
        &mut self,
        list: &mut L,
        role: MessageRole,
        markdown: &str,
        stamps: &PromptStamps,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        self.push(list, message_entry(role, markdown, stamps));
        FoldReport::PUSHED
    }

    /// Push one prose entry a later record still owns: a block that streams.
    pub(super) fn push_open_message<L>(
        &mut self,
        list: &mut L,
        role: MessageRole,
        markdown: &str,
        stamps: &PromptStamps,
    ) -> usize
    where
        L: TranscriptList + ?Sized,
    {
        self.push_open(list, message_entry(role, markdown, stamps))
    }

    /// Drop every entry from `len` on, and every cursor that named one.
    pub(super) fn truncate<L>(&mut self, list: &mut L, len: usize)
    where
        L: TranscriptList + ?Sized,
    {
        list.truncate(len);
        self.prune_open(len);
        if list.answer().start.is_some_and(|index| index >= len) {
            list.set_answer(StreamCursor::default());
        }
        if list.reasoning().start.is_some_and(|index| index >= len) {
            list.set_reasoning(StreamCursor::default());
        }
        if list.summary_start().is_some_and(|index| index >= len) {
            list.set_summary_start(None);
        }
    }

    /// Drop the entries a truncate to `len` removed from the open set.
    pub(super) fn prune_open(&mut self, len: usize) {
        self.open.retain(|index| *index < len);
    }
}

// endregion: --- Fold

// region:    --- Support

/// One prose entry, carrying the stamps it was handed verbatim.
fn message_entry(role: MessageRole, markdown: &str, stamps: &PromptStamps) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: stamps.millis,
        model: stamps.model.clone(),
        agent: stamps.agent.clone(),
    })
}

/// Whether `entry` is the streamed answer block a delta writes into.
pub(super) fn is_streamed_answer(entry: Option<&TranscriptEntry>) -> bool {
    matches!(
        entry,
        Some(TranscriptEntry::Message(message)) if message.role == MessageRole::Assistant
    )
}

/// The status an entry's glyph animates from, or `None` for an entry that never
/// carries one.
pub(super) fn entry_status(entry: &TranscriptEntry) -> Option<ItemStatus> {
    match entry {
        TranscriptEntry::Tool(tool) => Some(tool.status),
        TranscriptEntry::Task(task) => Some(task.status),
        TranscriptEntry::Reasoning(reasoning) => Some(reasoning.status),
        TranscriptEntry::Message(_) | TranscriptEntry::Notice(_) | TranscriptEntry::Banner(_) => {
            None
        }
    }
}

// endregion: --- Support

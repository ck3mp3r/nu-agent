//! The TTY transcript fold: one turn's records become the entry model's entries.
//!
//! The TUI folds the same records into the same entries; this is that shape
//! without the surface state the TUI owns — no scroll position, no expanded
//! rail, no open card. One entry per fact: a tool call is one entry for its whole
//! life, its card and its result written in place, and a call's reasoning is one
//! rail its settle morphs.

// region:    --- Modules

mod compaction;
mod reasoning;
mod streams;
mod tools;

// endregion: --- Modules

use std::collections::HashMap;

use agnt_kernel::{
    InferenceId, NoticeKind as RecordNotice, PromptStamps, SessionRecord, ToolCallId, ToolRecord,
};
use agnt_render::transcript::entry::{MessageEntry, NoticeEntry, TranscriptEntry};
use agnt_render::transcript::ir::{MessageRole, NoticeKind};
use agnt_render::transcript::renderer::ItemStatus;

// region:    --- Types

/// The prefix this drawer gives a turn-level error row.
const TURN_ERROR_PREFIX: &str = "Error: ";

/// One streamed block: where it sits in the entries, and the call it belongs to.
#[derive(Debug, Clone, Copy, Default)]
struct Cursor {
    start: Option<usize>,
    inference: Option<InferenceId>,
}

/// A card the gate owed a call: the content only the producer can supply.
#[derive(Debug, Clone)]
struct Card {
    content: Option<String>,
}

/// A turn's records folded into transcript entries.
#[derive(Debug, Clone, Default)]
pub(crate) struct TranscriptFold {
    entries: Vec<TranscriptEntry>,
    /// The streamed answer block of the call that opened it.
    answer: Cursor,
    /// The reasoning rail of the call that opened it.
    reasoning: Cursor,
    /// The streamed compaction summary block.
    summary_start: Option<usize>,
    /// Every dispatched call's entry, keyed by the call's own id.
    tools: HashMap<ToolCallId, usize>,
    /// Cards that arrived before their call did. The gate lane and the stream
    /// lane are independent publications, so a card can reach this fold ahead of
    /// the `Started` record it belongs to; it lands when that record folds.
    pending_cards: HashMap<ToolCallId, Card>,
}

// endregion: --- Types

// region:    --- Fold

impl TranscriptFold {
    /// The entries folded so far.
    pub(crate) fn entries(&self) -> &[TranscriptEntry] {
        &self.entries
    }

    /// The newest entry still running, when one is: the row a surface keeps live
    /// while the turn runs.
    pub(crate) fn running(&self) -> Option<&TranscriptEntry> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry_status(entry) == Some(ItemStatus::InProgress))
    }

    /// Fold one record into the transcript.
    pub(crate) fn fold(&mut self, record: &SessionRecord) {
        match record {
            SessionRecord::Prompt(prompt) => {
                self.push_message(MessageRole::User, &prompt.text, &prompt.stamps);
            }
            // A peer task that reached a terminal state is one user row, drawn
            // from the record's own derivation.
            SessionRecord::A2aTask(task) => {
                let facts = PromptStamps::default();
                self.push_message(MessageRole::User, &task.display_line(), &facts);
            }
            SessionRecord::Inference(record) => self.fold_inference(record),
            SessionRecord::Tool(ToolRecord::Started { call }) => self.start_tool(call),
            SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                elapsed_millis,
            }) => self.complete_tool(call, outcome, *elapsed_millis),
            SessionRecord::Permission(record) => self.fold_permission(record),
            SessionRecord::Compaction(record) => self.fold_compaction(record),
            SessionRecord::Notice(record) => match record.kind {
                RecordNotice::System => self.push_notice(record.text.clone()),
                RecordNotice::TurnError => {
                    self.push_notice(format!("{TURN_ERROR_PREFIX}{}", record.text));
                }
                // A warning is footer state, never a transcript row.
                RecordNotice::Warning => {}
            },
            // A session or turn boundary is the surface's own bookkeeping, not a
            // row: this transcript holds the one turn it was handed.
            SessionRecord::Session(_) | SessionRecord::Turn(_) => {}
        }
    }
}

// endregion: --- Fold

// region:    --- Support

impl TranscriptFold {
    /// Push `entry` and answer the index it landed on.
    fn push(&mut self, entry: TranscriptEntry) -> usize {
        let index = self.entries.len();
        self.entries.push(entry);
        index
    }

    fn push_notice(&mut self, text: String) {
        self.push(TranscriptEntry::Notice(NoticeEntry {
            kind: NoticeKind::System,
            text,
        }));
    }

    /// Push one prose entry, carrying the stamps it was handed verbatim.
    fn push_message(&mut self, role: MessageRole, markdown: &str, stamps: &PromptStamps) -> usize {
        self.push(TranscriptEntry::Message(MessageEntry {
            role,
            markdown: markdown.to_string(),
            timestamp_millis: stamps.millis,
            model: stamps.model.clone(),
            agent: stamps.agent.clone(),
        }))
    }

    /// Drop every entry from `len` on, and every cursor that named one.
    fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
        if self.answer.start.is_some_and(|index| index >= len) {
            self.answer = Cursor::default();
        }
        if self.reasoning.start.is_some_and(|index| index >= len) {
            self.reasoning = Cursor::default();
        }
        if self.summary_start.is_some_and(|index| index >= len) {
            self.summary_start = None;
        }
    }
}

/// The status an entry's glyph animates from, or `None` for an entry that never
/// carries one.
fn entry_status(entry: &TranscriptEntry) -> Option<ItemStatus> {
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

//! The drawer's entry list: the transcript's items, the fold ordinal, and the
//! streaming boundaries the fold keys its blocks on.
//!
//! The list is what a boundary indexes into, so the boundaries live here: a
//! surface that drops a row from the front moves them, and this one never does.

use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::fold::{StreamCursor, TranscriptList};
use agnt_render::transcript::manager::TranscriptManager;

// region:    --- Types

/// The items the drawer paints and the three streamed boundaries over them.
#[derive(Debug, Clone, Default)]
pub(super) struct FoldedList {
    /// The ordered truth of the frame, and the fold ordinal the fold numbers its
    /// records with.
    pub(super) manager: TranscriptManager,
    /// The streamed answer block of the call that opened it.
    answer: StreamCursor,
    /// The reasoning rail of the call that opened it.
    reasoning: StreamCursor,
    /// The streamed compaction summary block.
    summary_start: Option<usize>,
}

// endregion: --- Types

// region:    --- TranscriptList

impl TranscriptList for FoldedList {
    fn claim(&mut self) -> bool {
        self.manager.apply(self.manager.applied() + 1)
    }

    fn entries_len(&self) -> usize {
        self.manager.entries().count()
    }

    fn entry(&self, index: usize) -> Option<&TranscriptEntry> {
        self.manager.entry(index)
    }

    fn entry_mut(&mut self, index: usize) -> Option<&mut TranscriptEntry> {
        self.manager.entry_mut(index)
    }

    fn append(&mut self, entry: TranscriptEntry) -> usize {
        // A turn's transcript is bounded and its frame is one walk, so this
        // list never drops a row from the front.
        self.manager.append(entry)
    }

    fn truncate(&mut self, len: usize) {
        self.manager.truncate(len);
    }

    fn answer(&self) -> StreamCursor {
        self.answer
    }

    fn set_answer(&mut self, cursor: StreamCursor) {
        self.answer = cursor;
    }

    fn reasoning(&self) -> StreamCursor {
        self.reasoning
    }

    fn set_reasoning(&mut self, cursor: StreamCursor) {
        self.reasoning = cursor;
    }

    fn summary_start(&self) -> Option<usize> {
        self.summary_start
    }

    fn set_summary_start(&mut self, start: Option<usize>) {
        self.summary_start = start;
    }
}

// endregion: --- TranscriptList

// region:    --- Reset

impl FoldedList {
    /// Drop every item and every streamed boundary: a session boundary leaves no
    /// row of the departed session, and the fold ordinal stays monotone — the next
    /// record is a new record, never a replayed one.
    pub(super) fn reset(&mut self) {
        self.manager.truncate(0);
        self.answer = StreamCursor::default();
        self.reasoning = StreamCursor::default();
        self.summary_start = None;
    }
}

// endregion: --- Reset

//! The store as the record fold's list: its entries, and the streaming
//! boundaries the fold keys its blocks on.
//!
//! The boundaries live here because a cap eviction moves them: every push can
//! drop a row from the front, and the store is what knows the shift. The store
//! holds no fold ordinal — it folds what the bus delivers, once per record — so
//! it claims every record.

use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::fold::{StreamCursor, TranscriptList};

use super::TranscriptStore;

// region:    --- TranscriptList

impl TranscriptList for TranscriptStore {
    fn claim(&mut self) -> bool {
        true
    }

    fn entries_len(&self) -> usize {
        self.entries.len()
    }

    fn entry(&self, index: usize) -> Option<&TranscriptEntry> {
        self.entries.get(index)
    }

    fn entry_mut(&mut self, index: usize) -> Option<&mut TranscriptEntry> {
        // An in-place write is a content change: its cache identity moves, and
        // the frame that paints it re-measures it once.
        self.bump_revision(index);
        self.mark_stale(index);
        self.entries.get_mut(index)
    }

    fn append(&mut self, entry: TranscriptEntry) -> usize {
        self.insert_entry(entry);
        self.entries.len().saturating_sub(1)
    }

    fn truncate(&mut self, len: usize) {
        // The inherent `truncate` owns the eviction bookkeeping; the trait method
        // resolves to it.
        TranscriptStore::truncate(self, len);
    }

    fn answer(&self) -> StreamCursor {
        StreamCursor {
            start: self.assistant_stream_start,
            inference: self.assistant_stream_inference,
        }
    }

    fn set_answer(&mut self, cursor: StreamCursor) {
        // The diff matcher's answer describes the block that just closed: a new
        // call reopens the question, and the same call's moving boundary does not.
        if self.assistant_stream_inference != cursor.inference {
            self.reset_diff_gate();
        }
        self.assistant_stream_start = cursor.start;
        self.assistant_stream_inference = cursor.inference;
    }

    fn reasoning(&self) -> StreamCursor {
        StreamCursor {
            start: self.reasoning_stream_start,
            inference: self.reasoning_stream_inference,
        }
    }

    fn set_reasoning(&mut self, cursor: StreamCursor) {
        self.reasoning_stream_start = cursor.start;
        self.reasoning_stream_inference = cursor.inference;
    }

    fn summary_start(&self) -> Option<usize> {
        self.summary_stream_start
    }

    fn set_summary_start(&mut self, start: Option<usize>) {
        self.summary_stream_start = start;
    }
}

// endregion: --- TranscriptList

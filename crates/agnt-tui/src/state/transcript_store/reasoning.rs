//! The store's reasoning rail: the one entry a call's thinking renders into, and
//! the per-rail expansion state the surface toggles.
//!
//! The rail is a single entry for the call's whole reasoning, exactly as a tool
//! call is one entry for its whole life: the open pushes it with a live status,
//! the settle morphs that entry in place, and the retry discard truncates it back
//! off. Nothing here formats text — the entry's own derivations do.
//!
//! The expansion set is selection state, not entry data: it holds the ids of the
//! rails the user opened, and nothing else. An id is never reused, so a stale id
//! can never reopen a different rail — the set is pruned with the entries it
//! names.

use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::InferenceId;

use super::TranscriptStore;

// region:    --- TranscriptStore

impl TranscriptStore {
    /// Open the streamed reasoning rail of `inference`: a new call closes the
    /// previous rail, and one `InProgress` rail is pushed when none is open.
    ///
    /// The chunk that opens the rail is what pushes it, so a call whose blocks
    /// were redacted — which streams no delta at all — pushes nothing here; its
    /// settled record is the only source of its rail. Returns whether an entry
    /// was pushed.
    pub(crate) fn open_reasoning_rail(&mut self, inference: InferenceId) -> bool {
        if self.reasoning_stream_inference != Some(inference) {
            self.close_reasoning_stream();
            self.reasoning_stream_inference = Some(inference);
        }
        if self.reasoning_stream_start.is_some() {
            return false;
        }
        self.reasoning_stream_start = Some(self.entries.len());
        self.push_entry(TranscriptEntry::Reasoning(ReasoningEntry {
            status: ItemStatus::InProgress,
            thinking: None,
            redacted: false,
            elapsed_millis: None,
        }));
        true
    }

    /// Fold one streamed reasoning delta into the open rail in place.
    ///
    /// The rail keeps its identity: its text is replaced and its cached rows are
    /// marked stale, so a burst of deltas costs one measurement per painted frame
    /// instead of one per delta, and no entry is pushed or evicted per delta. The
    /// text the rail draws when the surface opens it is therefore live: the same
    /// data the widget already derives rows from, written while the call streams.
    /// Returns whether an open rail took the text.
    pub(crate) fn fold_reasoning_text(&mut self, thinking: String) -> bool {
        let Some(index) = self.reasoning_stream_start else {
            return false;
        };
        let Some(TranscriptEntry::Reasoning(entry)) = self.entries.get_mut(index) else {
            return false;
        };
        entry.thinking = Some(thinking);
        self.mark_stale(index);
        true
    }

    /// Settle the open rail of the active call: the spinner becomes `Done` and
    /// the settled text, disposition, and elapsed measure fill the entry in
    /// place.
    ///
    /// A call that streamed nothing has no rail to morph — a redacted block is
    /// that case — so the settled entry is pushed instead.
    ///
    /// The rail's boundary outlives the settle on purpose: a retried attempt's
    /// provisional output is discarded through the same reset the answer block
    /// goes through, and that reset truncates at whichever lane opened first. The
    /// boundary closes when the next call keys its own stream, at a stop, or with
    /// the answer block — so it never outlives the call it belongs to.
    pub(crate) fn settle_reasoning_rail(
        &mut self,
        inference: InferenceId,
        thinking: Option<String>,
        redacted: bool,
        elapsed_millis: Option<u64>,
    ) -> usize {
        let settled = ReasoningEntry {
            status: ItemStatus::Done,
            thinking,
            redacted,
            elapsed_millis,
        };
        // Only the rail of the call this record names is morphed: a record whose
        // call streamed nothing has no rail. A settle that names another call
        // leaves no boundary behind, because the boundary would then describe a
        // rail this record did not settle.
        let open = (self.reasoning_stream_inference == Some(inference))
            .then_some(self.reasoning_stream_start)
            .flatten();
        if open.is_none() {
            self.close_reasoning_stream();
        }
        if let Some(index) = open
            && matches!(self.entries.get(index), Some(TranscriptEntry::Reasoning(_)))
        {
            if let Some(TranscriptEntry::Reasoning(entry)) = self.entries.get_mut(index) {
                *entry = settled;
            }
            self.remeasure_entry_at(index);
            return index;
        }
        let index = self.entries.len();
        self.push_entry(TranscriptEntry::Reasoning(settled));
        index
    }

    /// Mark the open rail `status` when its call ended without a settle, keeping
    /// the boundary: a retried attempt's reset still has to cut it.
    ///
    /// Returns whether a rail changed. A call whose content settled no reasoning
    /// block lands here on its completion record, so a provider that streams
    /// thinking and then withholds the block still stops its spinner.
    pub(crate) fn finish_open_reasoning_rail(&mut self, status: ItemStatus) -> bool {
        let Some(index) = self.reasoning_stream_start else {
            return false;
        };
        if let Some(TranscriptEntry::Reasoning(entry)) = self.entries.get_mut(index)
            && entry.status == ItemStatus::InProgress
        {
            entry.status = status;
            self.remeasure_entry_at(index);
            return true;
        }
        false
    }

    /// Close the open rail `status` when the call ended without settling: a stop
    /// leaves no reasoning to show, and the spinner must not outlive the call.
    /// Returns whether a rail was closed.
    pub(crate) fn close_open_reasoning_rail(&mut self, status: ItemStatus) -> bool {
        let changed = self.finish_open_reasoning_rail(status);
        self.close_reasoning_stream();
        changed
    }

    /// Close the rail's stream cursor: the caller owns the entry it left, and the
    /// next call's first chunk opens a new rail.
    pub(crate) fn close_reasoning_stream(&mut self) {
        self.reasoning_stream_start = None;
        self.reasoning_stream_inference = None;
    }

    /// Toggle the most recent thinking element — streaming or settled — inline.
    ///
    /// The most recent rail is the one the eye is on: the call now thinking, or
    /// the one that just settled. No rail at all changes nothing. Returns whether
    /// a rail changed.
    pub(crate) fn toggle_current_reasoning(&mut self) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .rposition(|entry| matches!(entry, TranscriptEntry::Reasoning(_)))
        else {
            return false;
        };
        self.toggle_reasoning_at(index)
    }

    /// Collapse the most recent expanded rail, one rail per call.
    ///
    /// The most recent expanded rail is the one the eye is on. Only a rail the
    /// user opened changes: no expanded rail at all is a silent no-op. Nothing is
    /// settled and no status moves — collapsing is selection state alone.
    /// Returns whether a rail changed.
    pub(crate) fn collapse_latest_reasoning(&mut self) -> bool {
        let Some((index, version)) = (0..self.entries.len())
            .rev()
            .filter(|&index| matches!(self.entries.get(index), Some(TranscriptEntry::Reasoning(_))))
            .filter_map(|index| self.entry_version(index).map(|version| (index, version)))
            .find(|(_, version)| self.expanded_rails.contains(&version.id))
        else {
            return false;
        };
        self.expanded_rails.remove(&version.id);
        self.remeasure_entry_at(index);
        true
    }

    /// Toggle the rail at `index` inline: its text expands in place, or closes
    /// back to the one-liner, and only that rail changes.
    ///
    /// An entry that is not a rail changes nothing, so a click anywhere else is
    /// inert. Returns whether a rail changed.
    pub(crate) fn toggle_reasoning_at(&mut self, index: usize) -> bool {
        let Some(version) = self.entry_version(index) else {
            return false;
        };
        if !matches!(self.entries.get(index), Some(TranscriptEntry::Reasoning(_))) {
            return false;
        }
        if !self.expanded_rails.remove(&version.id) {
            self.expanded_rails.insert(version.id);
        }
        self.remeasure_entry_at(index);
        true
    }

    /// Whether entry `index` is a rail the user opened.
    pub(crate) fn is_reasoning_expanded(&self, index: usize) -> bool {
        self.entry_version(index)
            .is_some_and(|version| self.expanded_rails.contains(&version.id))
    }
}

// endregion: --- TranscriptStore

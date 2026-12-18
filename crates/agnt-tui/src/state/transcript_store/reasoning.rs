//! The store's reasoning rails: the per-rail expansion state the surface toggles.
//!
//! The rails themselves — the streaming entry and its settle — are the record
//! fold's. What stays here is selection state: it holds the ids of the rails the
//! user opened, and nothing else. An id is never reused, so a stale id can never
//! reopen a different rail — the set is pruned with the entries it names.

use agnt_render::transcript::entry::TranscriptEntry;

use super::TranscriptStore;

// region:    --- TranscriptStore

impl TranscriptStore {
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

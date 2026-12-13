//! The reasoning rail: one entry per call, morphed in place by its settle.
//!
//! The rail is the one live surface: while the call streams, a chunk writes the
//! accumulated thinking into the entry without pushing anything. The settle
//! fills the entry with what the call canonically reasoned; a call that streamed
//! nothing — a redacted block — has no rail to morph, so its settled entry is
//! pushed.

use agnt_kernel::InferenceId;
use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::renderer::ItemStatus;

use super::{Cursor, TranscriptFold};

// region:    --- Reasoning

impl TranscriptFold {
    /// Fold one reasoning delta into the open rail of the call it names.
    pub(super) fn fold_reasoning(&mut self, inference: InferenceId, aggregated: &str) {
        if aggregated.trim().is_empty() {
            return;
        }
        if self.reasoning.inference != Some(inference) {
            self.reasoning = Cursor {
                start: None,
                inference: Some(inference),
            };
        }
        let index = match self.reasoning.start {
            Some(index) => index,
            None => {
                let index = self.push(TranscriptEntry::Reasoning(ReasoningEntry {
                    status: ItemStatus::InProgress,
                    thinking: None,
                    redacted: false,
                    elapsed_millis: None,
                }));
                self.reasoning.start = Some(index);
                index
            }
        };
        if let Some(TranscriptEntry::Reasoning(entry)) = self.entries.get_mut(index) {
            entry.thinking = Some(aggregated.to_string());
        }
    }

    /// Settle the rail of the call the record names. A call that streamed
    /// nothing — a redacted block — has no rail to morph, so its settled entry is
    /// pushed.
    pub(super) fn settle_reasoning(
        &mut self,
        inference: InferenceId,
        thinking: Option<String>,
        redacted: bool,
        elapsed_millis: Option<u64>,
    ) {
        let settled = ReasoningEntry {
            status: ItemStatus::Done,
            thinking,
            redacted,
            elapsed_millis,
        };
        let open = (self.reasoning.inference == Some(inference))
            .then_some(self.reasoning.start)
            .flatten();
        if open.is_none() {
            self.reasoning = Cursor::default();
        }
        if let Some(index) = open
            && let Some(TranscriptEntry::Reasoning(entry)) = self.entries.get_mut(index)
        {
            *entry = settled;
            return;
        }
        self.push(TranscriptEntry::Reasoning(settled));
    }

    /// Stop the open rail's spinner without settling it.
    pub(super) fn finish_reasoning(&mut self, status: ItemStatus) {
        let Some(index) = self.reasoning.start else {
            return;
        };
        if let Some(TranscriptEntry::Reasoning(entry)) = self.entries.get_mut(index)
            && entry.status == ItemStatus::InProgress
        {
            entry.status = status;
        }
    }

    /// Stop the open rail and give up its boundary: the next call's delta opens a
    /// fresh rail.
    pub(super) fn close_reasoning(&mut self, status: ItemStatus) {
        self.finish_reasoning(status);
        self.reasoning = Cursor::default();
    }
}

// endregion: --- Reasoning

//! The reasoning rail: one entry per call, morphed in place by its settle.

use agnt_kernel::InferenceId;

use super::{FoldReport, StreamCursor, TranscriptFold, TranscriptList};
use crate::transcript::entry::{ReasoningEntry, TranscriptEntry};
use crate::transcript::renderer::ItemStatus;

// region:    --- Reasoning

impl TranscriptFold {
    /// Fold one reasoning delta into the open rail of the call it names.
    pub(super) fn fold_reasoning<L>(
        &mut self,
        list: &mut L,
        inference: InferenceId,
        aggregated: &str,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        if aggregated.trim().is_empty() {
            return FoldReport::NONE;
        }
        if list.reasoning().inference != Some(inference) {
            list.set_reasoning(StreamCursor {
                start: None,
                inference: Some(inference),
            });
        }
        let index = match list.reasoning().start {
            Some(index) => index,
            None => {
                let index = self.push_open(
                    list,
                    TranscriptEntry::Reasoning(ReasoningEntry {
                        status: ItemStatus::InProgress,
                        thinking: None,
                        redacted: false,
                        elapsed_millis: None,
                    }),
                );
                list.set_reasoning(StreamCursor {
                    start: Some(index),
                    inference: Some(inference),
                });
                index
            }
        };
        if let Some(TranscriptEntry::Reasoning(entry)) = list.entry_mut(index) {
            entry.thinking = Some(aggregated.to_string());
        }
        FoldReport::CHANGED
    }

    /// Settle the rail of the call the record names. A call that streamed
    /// nothing — a redacted block — has no rail to morph, so its settled entry is
    /// pushed.
    pub(super) fn settle_reasoning<L>(
        &mut self,
        list: &mut L,
        inference: InferenceId,
        thinking: Option<String>,
        redacted: bool,
        elapsed_millis: Option<u64>,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        let settled = ReasoningEntry {
            status: ItemStatus::Done,
            thinking,
            redacted,
            elapsed_millis,
        };
        let open = (list.reasoning().inference == Some(inference))
            .then_some(list.reasoning().start)
            .flatten();
        if open.is_none() {
            list.set_reasoning(StreamCursor::default());
        }
        if let Some(index) = open
            && let Some(TranscriptEntry::Reasoning(entry)) = list.entry_mut(index)
        {
            *entry = settled;
            self.close(index);
            return FoldReport::CHANGED;
        }
        self.push(list, TranscriptEntry::Reasoning(settled));
        FoldReport::CHANGED
    }

    /// Stop the open rail's spinner without settling it.
    pub(super) fn finish_reasoning<L>(&mut self, list: &mut L, status: ItemStatus) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        let Some(index) = list.reasoning().start else {
            return false;
        };
        let mut stopped = false;
        if let Some(TranscriptEntry::Reasoning(entry)) = list.entry_mut(index)
            && entry.status == ItemStatus::InProgress
        {
            entry.status = status;
            stopped = true;
        }
        // The rail has stopped turning: nothing a later record carries reaches
        // this entry, so its row is final.
        self.close(index);
        stopped
    }

    /// Stop the open rail and give up its boundary: the next call's delta opens a
    /// fresh rail.
    pub(super) fn close_reasoning<L>(&mut self, list: &mut L, status: ItemStatus) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        let stopped = self.finish_reasoning(list, status);
        list.set_reasoning(StreamCursor::default());
        stopped
    }
}

// endregion: --- Reasoning

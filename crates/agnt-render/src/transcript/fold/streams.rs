//! The streamed answer block and the stop report.
//!
//! The answer block is one entry per call: the first chunk of a call opens it
//! and every chunk replaces its markdown in place, so a burst of deltas costs no
//! entry. The stop report is an assistant row except for a user cancel, which is
//! the surface's own report and has no row here.

use agnt_kernel::{InferenceId, InferenceRecord, PromptStamps, StopCause};

use super::support::is_streamed_answer;
use super::{FoldReport, StreamCursor, TranscriptFold, TranscriptList};
use crate::transcript::entry::TranscriptEntry;
use crate::transcript::ir::MessageRole;
use crate::transcript::renderer::ItemStatus;

// region:    --- Inference

impl TranscriptFold {
    pub(super) fn fold_inference<L>(&mut self, list: &mut L, record: &InferenceRecord) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        match record {
            InferenceRecord::Started { inference } => {
                self.key_lanes(list, *inference);
                FoldReport::NONE
            }
            InferenceRecord::Chunk {
                inference,
                aggregated,
                ..
            } => self.fold_answer(list, *inference, aggregated),
            InferenceRecord::ReasoningChunk {
                inference,
                aggregated,
                ..
            } => self.fold_reasoning(list, *inference, aggregated),
            InferenceRecord::ReasoningSettled {
                inference,
                thinking,
                redacted,
                elapsed_millis,
            } => self.settle_reasoning(
                list,
                *inference,
                thinking.clone(),
                *redacted,
                *elapsed_millis,
            ),
            // A call whose content carried no reasoning block publishes no
            // settle, so this is where its rail stops spinning. The call is over,
            // so its answer block stops growing with it.
            InferenceRecord::Completed { .. } => {
                let stopped = self.finish_reasoning(list, ItemStatus::Done);
                let closed = self.close_answer(list);
                FoldReport {
                    changed: stopped || closed,
                    pushed: false,
                }
            }
            InferenceRecord::Stopped { cause, reason } => self.fold_stopped(list, *cause, reason),
        }
    }

    /// Key the answer block and the rail on `inference`: another call's block is
    /// closed, the same call's is kept.
    ///
    /// A surface calls this before it consults a per-call cache of its own — the
    /// pane's echo filter is one — so the cache is invalidated by the same event
    /// that moves the lanes.
    pub fn key_lanes<L>(&mut self, list: &mut L, inference: InferenceId)
    where
        L: TranscriptList + ?Sized,
    {
        if list.answer().inference != Some(inference) {
            list.set_answer(StreamCursor {
                start: None,
                inference: Some(inference),
            });
        }
        if list.reasoning().inference != Some(inference) {
            list.set_reasoning(StreamCursor::default());
        }
    }

    /// Fold one streamed delta into the answer block of the call it names.
    pub(super) fn fold_answer<L>(
        &mut self,
        list: &mut L,
        inference: InferenceId,
        aggregated: &str,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        let text = aggregated.trim();
        if text.is_empty() {
            return FoldReport::NONE;
        }
        self.key_lanes(list, inference);
        let Some(index) = list.answer().start else {
            return self.push_streamed_answer(list, inference, text);
        };
        // The block the cursor named can leave the list under it: a surface that
        // drops a repeated echo cuts the block back to where it opened. The
        // delta then opens the block again where the cursor stands.
        if !is_streamed_answer(list.entry(index)) {
            self.truncate(list, index);
            return self.push_streamed_answer(list, inference, text);
        }
        if let Some(TranscriptEntry::Message(message)) = list.entry_mut(index) {
            message.markdown = text.to_string();
        }
        FoldReport::CHANGED
    }

    /// Push the answer block at the cursor and write the delta into it.
    fn push_streamed_answer<L>(
        &mut self,
        list: &mut L,
        inference: InferenceId,
        text: &str,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        let index =
            self.push_open_message(list, MessageRole::Assistant, text, &PromptStamps::default());
        list.set_answer(StreamCursor {
            start: Some(index),
            inference: Some(inference),
        });
        FoldReport::PUSHED
    }

    fn fold_stopped<L>(&mut self, list: &mut L, cause: StopCause, reason: &str) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        // The call that was thinking is over, so its rail must not keep a
        // spinner: the reasoning it streamed is not settled content. The answer
        // block it was writing stops growing with it.
        self.close_reasoning(list, ItemStatus::Cancelled);
        self.close_answer(list);
        list.set_answer(StreamCursor::default());
        // A user cancel is the surface's own report, not transcript content.
        if cause == StopCause::UserCancelled {
            return FoldReport::CHANGED;
        }
        let facts = PromptStamps::default();
        self.push_message(list, MessageRole::Assistant, reason.trim(), &facts)
    }

    /// The answer block's call ended, so no later record extends it.
    pub(super) fn close_answer<L>(&mut self, list: &mut L) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        let Some(index) = list.answer().start else {
            return false;
        };
        self.close(index);
        true
    }
}

// endregion: --- Inference

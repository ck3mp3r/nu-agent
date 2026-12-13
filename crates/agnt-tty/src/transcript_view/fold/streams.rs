//! The streamed answer block and the stop report.
//!
//! The answer block is one entry per call: the first chunk of a call opens it
//! and every chunk replaces its markdown in place, so a burst of deltas costs no
//! entry. The stop report is an assistant row except for a user cancel, which is
//! the surface's own status line and has no row here.

use agnt_kernel::{InferenceId, InferenceRecord, PromptStamps, StopCause};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::renderer::ItemStatus;

use super::{Cursor, TranscriptFold};

// region:    --- Inference

impl TranscriptFold {
    pub(super) fn fold_inference(&mut self, record: &InferenceRecord) {
        match record {
            InferenceRecord::Started { inference } => self.key_answer(*inference),
            InferenceRecord::Chunk {
                inference,
                aggregated,
                ..
            } => self.fold_answer(*inference, aggregated),
            InferenceRecord::ReasoningChunk {
                inference,
                aggregated,
                ..
            } => self.fold_reasoning(*inference, aggregated),
            InferenceRecord::ReasoningSettled {
                inference,
                thinking,
                redacted,
                elapsed_millis,
            } => self.settle_reasoning(*inference, thinking.clone(), *redacted, *elapsed_millis),
            // A call whose content carried no reasoning block publishes no
            // settle, so this is where its rail stops spinning.
            InferenceRecord::Completed { .. } => self.finish_reasoning(ItemStatus::Done),
            InferenceRecord::Stopped { cause, reason } => self.fold_stopped(*cause, reason),
        }
    }

    /// Key the answer block and the rail on `inference`: another call's block is
    /// closed, the same call's is kept.
    fn key_answer(&mut self, inference: InferenceId) {
        if self.answer.inference != Some(inference) {
            self.answer = Cursor {
                start: None,
                inference: Some(inference),
            };
        }
        if self.reasoning.inference != Some(inference) {
            self.reasoning = Cursor::default();
        }
    }

    /// Fold one streamed delta into the answer block of the call it names.
    fn fold_answer(&mut self, inference: InferenceId, aggregated: &str) {
        let text = aggregated.trim();
        if text.is_empty() {
            return;
        }
        self.key_answer(inference);
        let index = match self.answer.start {
            Some(index) => index,
            None => {
                let facts = PromptStamps::default();
                let index = self.push_message(MessageRole::Assistant, "", &facts);
                self.answer.start = Some(index);
                index
            }
        };
        if let Some(TranscriptEntry::Message(message)) = self.entries.get_mut(index) {
            message.markdown = text.to_string();
        }
    }

    fn fold_stopped(&mut self, cause: StopCause, reason: &str) {
        // The call that was thinking is over, so its rail must not keep a
        // spinner: the reasoning it streamed is not settled content.
        self.close_reasoning(ItemStatus::Cancelled);
        self.answer = Cursor::default();
        // A user cancel is the surface's own report, not transcript content: the
        // TUI shows it on its status line and this surface has none.
        if cause == StopCause::UserCancelled {
            return;
        }
        let facts = PromptStamps::default();
        self.push_message(MessageRole::Assistant, reason.trim(), &facts);
    }
}

// endregion: --- Inference

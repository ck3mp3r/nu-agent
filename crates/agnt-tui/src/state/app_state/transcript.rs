//! The transcript's surface effects: the one record mapping both surfaces
//! share, the drawer's echo filter, and the scroll the rows it writes are
//! followed by.

use agnt_kernel::{InferenceId, SessionRecord};
use agnt_render::transcript::fold::{FoldReport, NoDoor, TranscriptList};

use super::AppState;

// region:    --- Records

impl AppState {
    /// Fold one record's entries into the transcript through the mapping both
    /// surfaces share.
    pub(crate) fn fold_record(&mut self, record: &SessionRecord) -> FoldReport {
        self.record_fold
            .apply(&mut self.transcript, record, &NoDoor, now_millis())
    }

    /// Fold one streamed answer delta, whichever lane carried it.
    ///
    /// A text that repeats the diff the nearest tool entry already shows is
    /// already on screen, so it is not stored a second time.
    pub(crate) fn fold_answer_chunk(&mut self, inference: InferenceId, aggregated: &str) -> bool {
        let trimmed = aggregated.trim();
        if trimmed.is_empty() {
            return false;
        }
        // Key the lanes first: the echo filter's window describes this call, so
        // the call that moves the lanes is the one that reopens the question.
        self.record_fold.key_lanes(&mut self.transcript, inference);
        if self
            .llm
            .repeats_nearest_tool_diff(&mut self.transcript, trimmed)
        {
            // The echo is already on screen: the provisional block stops
            // growing, and the next real delta opens it again.
            if let Some(start) = self.transcript.answer().start {
                self.transcript.truncate(start);
            }
            return false;
        }
        let report =
            self.record_fold
                .apply_answer_chunk(&mut self.transcript, inference, aggregated);
        if report.changed {
            self.scroll.scroll_transcript_to_bottom();
        }
        report.changed
    }

    /// Fold one streamed reasoning delta into the rail of the call it names.
    pub(crate) fn fold_reasoning_chunk(
        &mut self,
        inference: InferenceId,
        aggregated: &str,
    ) -> bool {
        let report =
            self.record_fold
                .apply_reasoning_chunk(&mut self.transcript, inference, aggregated);
        if report.pushed {
            self.scroll.scroll_transcript_to_bottom();
        }
        report.changed
    }

    /// Discard the blocks the active call streamed so far: a retried call's
    /// output was provisional.
    pub(crate) fn discard_streamed(&mut self) -> bool {
        self.record_fold.discard_streamed(&mut self.transcript)
    }

    /// Record a turn-level error and close the turn it reports.
    ///
    /// The narration lane carries the same error the record lane does, so both
    /// paint the one row and end the turn.
    pub(crate) fn fold_turn_error(&mut self, text: &str) -> bool {
        self.record_fold
            .apply_turn_error(&mut self.transcript, text);
        self.release_turn()
    }
}

// endregion: --- Records

// region:    --- Support

/// The current instant in Unix milliseconds, when the clock can report it.
///
/// The drawer's own clock: a record carries no stamp of its own, so the fold's
/// instant is what its row shows. An unreadable clock leaves the fact absent.
fn now_millis() -> Option<i64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_millis() as i64)
}

// endregion: --- Support

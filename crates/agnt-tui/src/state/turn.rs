//! Turn domain: turn completion — finalize the cycle and close the transcript
//! block.

use super::transcript_store::TranscriptStore;
use super::{StatusMessageKind, StatusState};

/// Turn-domain state. The prompt-cycle completion itself (prompt queue +
/// phase) stays with `AppState::finalize_cycle`, which the reducer calls
/// before folding a completed turn here.
#[derive(Debug, Clone, Default)]
pub struct TurnState;

impl TurnState {
    /// Fold a `TurnCompleted` event: unlock the input and close the transcript
    /// block of the finished turn.
    ///
    /// The turn is over, so a rail still streaming is `Cancelled`, never `Done`:
    /// the reasoning it streamed is not settled content, and its spinner must not
    /// outlive the turn. A rail that already settled stays `Done` — only an
    /// `InProgress` rail is morphed.
    pub(crate) fn finalize(
        &mut self,
        store: &mut TranscriptStore,
        status: &mut StatusState,
        input_locked: &mut bool,
    ) -> bool {
        // No explicit spacer: push_entry's unified rule separates the next
        // turn's entries from this one.
        *input_locked = false;
        // Clear only Neutral status messages. Warning-kind messages survive
        // turn finalize and expire via their own 15 s TTL — a repetition-stop
        // warning arrives just before `TurnRecord::Completed` and must not be
        // wiped by it.
        if status.message.kind() == StatusMessageKind::Neutral {
            status.message.clear();
        }
        // The turn's call is over, so a rail it left streaming must not keep a
        // spinner: an errored turn publishes no stop record, and this release is
        // its only close. A settled rail is untouched, and the boundary is
        // consumed so the next call opens a fresh rail instead of re-keying a
        // stale one.
        store.close_open_reasoning_rail(agnt_render::transcript::renderer::ItemStatus::Cancelled);
        // Reset streaming state when the LLM response is complete
        store.close_assistant_stream();
        true
    }
}

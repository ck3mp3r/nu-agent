//! Hydration = record replay.
//!
//! A persisted session arrives as the same [`SessionRecord`] log a live turn
//! produces, then folds through the same reducer a live record takes. There is
//! no second hydration path: the transcript-path state a resumed session shows
//! (entries, status tokens, compaction bookkeeping) is the fold of that log, so
//! a replay and a live reduction of the same facts cannot disagree.
//!
//! The store stays the persistence: the log is the store's own row projection,
//! and a replay only folds and discards the effects.

use agnt_runtime::protocol::events::{SessionRecord, TurnRecord};

use super::{AppState, PromptFacts};
use crate::interaction::cancel::CancelController;
use crate::interaction::reducer::{Fold, RenderInput, prompt_facts};

// region:    --- Types

/// A replayed prompt row: history, folded through the submit queue's own lane.
///
/// The row's placement belongs to the queue machinery — enqueue here, and the
/// replay drain coalesces and places the row exactly as a live submission
/// would, which is what keeps one block per run and leaves the prompt in the
/// input history. The submit lane's slash handling is deliberately absent: a
/// persisted user row is never a slash command, and no `OrchestratorEvent` the
/// replay drain produces survives the record.
struct ReplayedPrompt<'a> {
    text: &'a str,
    facts: PromptFacts,
}

impl Fold for ReplayedPrompt<'_> {
    fn fold(self, state: &mut AppState, _cancel_controller: Option<&CancelController>) -> bool {
        state.enqueue_prompt_with_facts(self.text.to_string(), self.facts);
        true
    }
}

/// A replayed turn boundary: the log's history ends every turn it closed, so
/// the restored surface is at rest exactly as the live turn left it.
///
/// The live release belongs to the strict spine alone; the replay is not an
/// observer of a live turn, it is the drawer restoring history. Both run the
/// one release sequence.
struct ReplayedTurnBoundary;

impl Fold for ReplayedTurnBoundary {
    fn fold(self, state: &mut AppState, _cancel_controller: Option<&CancelController>) -> bool {
        state.release_turn()
    }
}

// endregion: --- Types

// region:    --- Public

impl AppState {
    /// Fold one record log through the reducer.
    ///
    /// The replayed effects are not re-executed: the queue the fold fills is
    /// consumed and dropped.
    pub(crate) fn replay_records(&mut self, records: impl IntoIterator<Item = SessionRecord>) {
        let cancel_controller = CancelController::default();
        // The log's records are a replay, not this process's live run: an entry
        // they fold keeps no timing, whatever the record stream's session
        // boundary says.
        self.record_fold.set_replay(true);
        for record in records {
            match &record {
                // The records whose fold the log cannot carry as-is. One the replay
                // label names for the drawer: the prompt row the submit queue places
                // once the replay drain consumes it. One is the turn boundary: the
                // ring's completed record is display-only, so the drawer's replay
                // restores the turn at rest itself. A compaction completion needs no
                // interception: the store persists it with no source, and the fold
                // names a source-less sweep `history`.
                SessionRecord::Prompt(record) => {
                    self.reduce(
                        ReplayedPrompt {
                            text: &record.text,
                            facts: prompt_facts(&record.stamps),
                        },
                        None,
                    );
                }
                SessionRecord::Turn(TurnRecord::Completed { .. }) => {
                    self.reduce(ReplayedTurnBoundary, None);
                }
                other => {
                    self.reduce(RenderInput::Record(other), None);
                }
            }
            // Effects out, never in: the replayed log's outbound effects are not
            // re-executed, and they do not queue for delivery either. A prompt
            // submission is the drain's only visible result; a persisted slash
            // command must not re-open its panel now.
            self.discard_pending_events(&cancel_controller);
            while self.take_next_launch_request().is_some() {}
        }
        self.record_fold.set_replay(false);
    }
}

//! The cancel gesture's state: the turn a cancel is asked for, and the notice a lost
//! arm leaves.
//!
//! The gesture has one memory — the transient line — so nothing here can disagree with
//! what a user reads: the confirmation's arm is the message it drew, and the stop
//! marker outlives the turn it stopped. The line itself is read and written by
//! [`super::note`], which is the one place a note's window is decided.

// region:    --- Modules

use crate::tty_loop::effect::Effect;
use crate::tty_loop::status::StatusNote;

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Whether the press is the empty line's cancel: a turn owns the line, nothing is
    /// typed, and at least one prompt waits behind the turn. Any other empty press
    /// queues nothing and cancels nothing.
    pub(super) fn empty_line_cancels(&self) -> bool {
        self.composer.draft().is_empty() && self.composer.queue().next().is_some()
    }

    /// Ask for the running turn to be stopped, and carry the marker it leaves.
    pub(super) fn cancel_turn(&mut self) -> Effect {
        self.write_note(StatusNote::TurnStopped);
        Effect::CancelTurn
    }
}

// endregion: --- Methods

// region:    --- Support

impl LoopModel {
    /// Fold the settle that ends a turn into the cancel gesture's state.
    ///
    /// An arm the settle took with it is spent here, and the next press on the idle
    /// line is owed the notice that nothing was left to cancel. A line the turn itself
    /// wrote — the arm, the owed notice, the apply it held back — is about a turn that
    /// is now over, so it goes with it; the stop marker is the one line that stays,
    /// because a marker that vanished with its own turn would never be read.
    pub(super) fn settle_cancel(&mut self) {
        if self.cancel_armed() {
            self.settle_notice = true;
        }
        if self
            .message
            .as_ref()
            .is_some_and(|message| message.note().leaves_with_the_turn())
        {
            self.message = None;
        }
    }
}

// endregion: --- Support

//! The turn a submission becomes: the request the line hands out, and the queued
//! stack that becomes the next one.
//!
//! The facts a prompt carries are read here, at its accept: the turn starts later
//! than the line took the submission, so a queued prompt can wait through a switch
//! and still name the session that accepted it.
//!
//! A turn starting is what spends the line the turn before it left: the stop marker
//! belongs to the turn it stopped, so it leaves here.

// region:    --- Modules

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::TurnRequest;

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Lock the line and hand the turn `request` out.
    pub(super) fn start_turn(&mut self, request: TurnRequest) -> Effect {
        self.composer.set_locked(true);
        self.message = None;
        Effect::RunTurn(request)
    }

    /// The request a submission becomes: the prompt, and the facts its accept knew.
    pub(super) fn request(&self, prompt: String) -> TurnRequest {
        TurnRequest {
            prompt,
            stamps: self.status.stamps(),
        }
    }

    /// Start the queued stack as the next turn, when the settle arrives with prompts
    /// queued.
    ///
    /// The queue drains as one submission: the stack the user built behind the turn
    /// is one prompt, so its turn is one turn, carrying the facts the prompt that
    /// opened the stack was accepted with.
    pub(super) fn drain_queue(&mut self) -> Effect {
        let Some((prompt, stamps)) = self.composer.take_queue() else {
            return Effect::None;
        };
        self.start_turn(TurnRequest { prompt, stamps })
    }
}

// endregion: --- Methods

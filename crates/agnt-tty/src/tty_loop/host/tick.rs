//! The loop's animation beat: how long a running turn's wait lasts, and the message a
//! wait that runs out produces.
//!
//! The loop is a message loop, and nothing arrives while a turn runs — its records fold
//! on the mode's side and reach the loop as rows. A footer that only repainted on a
//! message would therefore hold the spinner's first frame from the turn's start to its
//! settle. While a turn owns the line the loop waits one cadence at a time instead of
//! waiting without bound, and a wait that runs out *is* the beat: the animation's own
//! message, which no outside end sends.
//!
//! The beat lives here, in the host, and never in a view: the cadence is the shared
//! footer model's, and the clock reading a paint uses is the host's own.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use agnt_render::footer::SPINNER_CADENCE_MS;

use super::super::msg::LoopMsg;

// region:    --- Types

/// How long a running turn's wait for the next message lasts before the loop beats the
/// animation itself: one spinner step, the cadence the shared footer model names.
const TURN_WAIT: Duration = Duration::from_millis(SPINNER_CADENCE_MS as u64);

// endregion: --- Types

// region:    --- Functions

/// The next message, waiting one cadence while a turn owns the line and without a bound
/// while none does.
///
/// A wait that runs out while the turn runs is the animation's beat: the loop folds the
/// tick exactly as it folds every other message, and the paint that follows reads the
/// clock a running indicator animates at. An idle line waits for a message with no bound,
/// so a quiet session paints nothing at all.
pub(super) fn next_message(messages: &Receiver<LoopMsg>, running: bool) -> Result<LoopMsg, String> {
    if !running {
        return messages.recv().map_err(closed);
    }
    match messages.recv_timeout(TURN_WAIT) {
        Ok(msg) => Ok(msg),
        Err(RecvTimeoutError::Timeout) => Ok(LoopMsg::Tick),
        Err(RecvTimeoutError::Disconnected) => Err(closed(RecvTimeoutError::Disconnected)),
    }
}

// endregion: --- Functions

// region:    --- Support

/// The reason a loop ends on a channel that stopped carrying messages.
fn closed(err: impl core::fmt::Display) -> String {
    format!("the loop channel closed: {err}")
}

// endregion: --- Support

//! The transient line through the model: the one writer, the one read, and the window
//! each kind of note lives for.
//!
//! Every note comes from an end that knows its kind — the cancel gesture's arm, the
//! turn's stop marker, a deferred apply, a narrated warning — so the window is decided
//! here, once, from the kind. The windows are fields on the model rather than consts
//! alone, because a window only a const can express is one no test can expire without
//! sleeping the seconds it lives for.

// region:    --- Modules

use std::time::{Duration, Instant};

use crate::tty_loop::status::{StatusMessage, StatusNote};

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// The transient line the status row draws, while one is still live.
    ///
    /// The clock is read here rather than carried in: the message is stamped when it was
    /// written, and a row derived from an expired message is the one row a user must
    /// never read. A note with no window never expires, so the stop marker stays until
    /// the next turn starts.
    pub(crate) fn message(&self) -> Option<&StatusNote> {
        let message = self.message.as_ref()?;
        (!message.expired(Instant::now())).then(|| message.note())
    }

    /// Write `note` onto the status line, stamped now, living for its kind's window.
    pub(super) fn write_note(&mut self, note: StatusNote) {
        let window = self.window_for(&note);
        self.message = Some(StatusMessage::new(note, window));
    }

    /// The window `note` lives for, or `None` for the stop marker — the one line only
    /// the next turn start or a session move retires.
    fn window_for(&self, note: &StatusNote) -> Option<Duration> {
        match note {
            StatusNote::CancelArmed | StatusNote::TurnFinished | StatusNote::Deferred(_) => {
                Some(self.message_window)
            }
            StatusNote::Warning(_) => Some(self.warning_window),
            StatusNote::TurnStopped => None,
        }
    }
}

// endregion: --- Methods

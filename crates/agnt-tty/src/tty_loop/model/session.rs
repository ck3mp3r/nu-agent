//! The session move: what the display the leaving session was showing does not carry
//! across into the one that arrives (:951).
//!
//! `phase`, the input lock, an open card, the compaction display, and the status line
//! belong to the surface and not to a session, so the session that left can leave them
//! set and the session that arrives would inherit them: a card that swallows every key,
//! a live tail for a sweep whose rows the boundary dropped, a marker with no lifetime
//! of its own. Both boundaries settle them the same way — a switch, whose arriving
//! history the host paints below its own row, and `/new`, whose session has none.
//!
//! A turn still running keeps its own display. The lock is this surface's one record of
//! a turn that owns the line, so it is the test: with the line owned, the tail being
//! grown, the rails the user opened, and the arm the press wrote are the running turn's,
//! and only what the surface wrote around it is settled.

// region:    --- Modules

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Settle the display the session that left was showing.
    ///
    /// The status line's transient message and an open permission card are the
    /// surface's, not a session's: the card answers a request the departing session
    /// owned, so a surface that kept it could only dismiss it, and the line is that
    /// session's report to a surface that is no longer talking to it.
    ///
    /// The live tail and the rails opened in it are the running turn's own, so they go
    /// only with no turn owning the line — with none, the tail is the departed session's
    /// compaction display, and there is no busy phase left to strand.
    pub(super) fn settle_session_move(&mut self) {
        self.message = None;
        self.settle_notice = false;
        self.gate = None;
        if self.composer.locked() {
            return;
        }
        self.tail.clear();
        self.expanded.clear();
    }
}

// endregion: --- Methods

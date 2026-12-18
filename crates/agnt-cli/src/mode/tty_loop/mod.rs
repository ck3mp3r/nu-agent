//! The TTY session with no prompt: the interactive loop hosting the turns.
//!
//! The loop owns the terminal — it reads the keys, paints the prompt line and
//! gives raw mode back — and this module is the other half. It hands the loop a
//! turn start, runs each turn the loop asks for on the runtime the session keeps
//! alive across them, and posts the turn's report back as the message the loop
//! paints.
//!
//! The two halves meet on plain channels, so the loop learns nothing of the
//! runtime and this module learns nothing of the terminal. The same channels carry
//! the peer lanes an A2A session serves: a turn the mode runs for a peer reaches
//! the loop as a transcript frame.

// region:    --- Modules

pub(crate) mod command;
mod host;
pub(crate) mod location;
pub(crate) mod selection;
mod turn;

pub(crate) use host::{TerminalLoop, opens_loop, run_tty_loop_mode};
pub(super) use selection::apply_selection;

// endregion: --- Modules

use std::sync::mpsc::Receiver;

use agnt_runtime::protocol::events::PermissionRecord;
use agnt_tty::{LoopPosting, SelectionAsk, SelectionSink, SwitchReport};

// region:    --- Types

/// The loop's turn start: one turn request in, and no waiting on it.
///
/// The seam is a trait rather than a closure so the loop's run is generic over it
/// and no boxed callback crosses the boundary: what the mode hands over is the
/// request — the prompt and the footer facts its accept knew — and the turn's
/// report comes back on the postings channel, never through a second hand.
pub(crate) use agnt_tty::TurnRunner as StartTurn;

/// The loop's selection hand: a confirmed row leaves as what it asks for — the
/// runtime request its pool names, or the command line its palette row names —
/// and the mode answers the same row on `switches` or on `postings`.
///
/// The hand is the queue the mode's select reads: the loop confirms a row and the
/// ask is posted, so the loop never awaits what the mode applies. It is a type of
/// its own rather than a boxed callback, so the seam is the channel that carries
/// the ask and nothing is erased on the way.
pub(crate) struct SelectionHand {
    requests: tokio::sync::mpsc::UnboundedSender<SelectionAsk>,
}

/// The three catalogs the loop builds its picker pools from, the ink it draws its
/// own rows in, and the drawer the session's transcript is planned from, in the
/// order its own `PickerPools` reads them.
pub(crate) type PickerCatalogs = agnt_tty::LoopSurface;

/// The mode's hand to the loop: what the loop sends it, and what it sends back.
///
/// The two directions are one hand, so they ride one bundle: a confirmed row
/// leaves as the runtime request the mode applies, the switch it applied comes
/// back as the row the loop paints, and what the mode learns beside keys — a peer
/// turn's frame, a command's rows — arrives the same way.
pub(crate) struct ModeHand {
    /// The loop's outward end: a confirmed picker row leaves as the runtime
    /// request its pool names.
    pub selections: SelectionHand,
    /// The loop's other outward end: the cancel it asks for when the user stops the
    /// turn it hosts. The loop is synchronous, so the hand is a plain channel and
    /// the mode publishes the signal.
    pub cancels: std::sync::mpsc::Sender<()>,
    /// The switches the mode applied, so the loop paints the outcome.
    pub switches: Receiver<SwitchReport>,
    /// What the mode hands the loop beside keys.
    pub postings: Receiver<LoopPosting>,
}

/// The loop, as the mode runs it.
///
/// The terminal read blocks until the user types something, so the run is the one
/// dependency of this host a test cannot satisfy. A script that asks for the
/// turns it wants stands in for the terminal; the turns themselves stay real.
pub(crate) trait LoopRun<W> {
    /// Run the loop on this thread until it quits.
    fn run<T>(
        &self,
        writer: W,
        start_turn: T,
        gates: (
            Receiver<PermissionRecord>,
            std::sync::mpsc::Sender<PermissionRecord>,
        ),
        hand: ModeHand,
        catalogs: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static;
}

// endregion: --- Types

// region:    --- Constructors

impl SelectionHand {
    /// A hand over the queue the mode's select reads the ask from.
    pub(crate) fn new(requests: tokio::sync::mpsc::UnboundedSender<SelectionAsk>) -> Self {
        Self { requests }
    }
}

// endregion: --- Constructors

// region:    --- Trait Implementations

impl SelectionSink for SelectionHand {
    fn apply(&self, ask: SelectionAsk) {
        if self.requests.send(ask).is_err() {
            log::warn!("the selection reached no one: the mode is gone");
        }
    }
}

// endregion: --- Trait Implementations

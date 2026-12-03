//! What may interrupt a plugin evaluation, and the gate that settles it.

// region:    --- Modules

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::support::lock;

// endregion: --- Modules

// region:    --- Types

/// What may interrupt a plugin evaluation.
///
/// The class is read once per eval, at the one chokepoint every plugin
/// evaluation passes: the state's [`Signals`](nu_protocol::Signals) is swapped
/// for the class's own for the length of the call and restored afterwards.
///
/// A turn cancel may interrupt what the turn itself started — a plugin tool call
/// — and nothing else. The handler evaluations that settle a turn's beats finish,
/// whatever the turn they serve does: a beat taken by its own turn is a turn that
/// ends without its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvalClass {
    /// A plugin tool call: the turn-scoped interrupt flag.
    Tool,
    /// A lifecycle handler settling a beat: never interruptible.
    Lifecycle,
    /// A prompt filter's augmentation: never interruptible.
    Prompt,
}

/// The turn's interrupt gate: the flag a plugin tool's `exec` reads, and the
/// in-flight accounting that decides when the flag may be cleared.
///
/// The flag is turn-scoped, but a turn can end before the calls it started do: a
/// cancel answers the turn while its plugin tool call — and the `exec` child that
/// call started — are still running. Clearing the flag at the turn's scope exit
/// would disarm the very kill the cancel raised. So the scope exit only records
/// the intent when a call is in flight, and the last call to finish performs the
/// clear. The interrupt outlives its turn; it never outlives its consumers.
#[derive(Clone, Default)]
pub(crate) struct ToolGate {
    interrupt: Arc<AtomicBool>,
    state: Arc<Mutex<GateState>>,
}

/// The gate's accounting: how many tool evaluations are running, and whether a
/// turn's scope exit asked for the flag to be cleared once they are done.
#[derive(Default)]
struct GateState {
    in_flight: usize,
    pending_clear: bool,
}

// endregion: --- Types

// region:    --- ToolGate

impl ToolGate {
    /// A gate whose flag starts clear.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The flag itself: the `Signals` source a tool evaluation reads.
    pub(crate) fn interrupt(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.interrupt)
    }

    /// Take the gate for one tool evaluation.
    pub(crate) fn enter(&self) {
        lock(&self.state).in_flight += 1;
    }

    /// Release the gate, clearing the flag when this was the last evaluation and
    /// a turn's scope exit is waiting for it.
    pub(crate) fn leave(&self) {
        let mut state = lock(&self.state);
        state.in_flight = state.in_flight.saturating_sub(1);
        if state.in_flight == 0 && state.pending_clear {
            state.pending_clear = false;
            self.interrupt.store(false, Ordering::Relaxed);
        }
    }

    /// The turn's scope exits: clear the flag now, or — when the turn's own calls
    /// are still running — ask the last of them to clear it.
    pub(crate) fn turn_exit(&self) {
        let mut state = lock(&self.state);
        if state.in_flight == 0 {
            self.interrupt.store(false, Ordering::Relaxed);
        } else {
            state.pending_clear = true;
        }
    }
}

// endregion: --- ToolGate

//! The thinking clock of one completion call.
//!
//! The rail's one-liner reports how long the model thought, which no record
//! carries before the settle: the clock starts at the call's first reasoning
//! delta and stops at that call's settle. It is wall clock, so it is a producer
//! fact — a drawer never derives it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use agnt_kernel::InferenceId;

// region:    --- Types

/// The instant each streaming call started thinking.
///
/// One call is in flight at a time, so one slot is enough: a delta of another
/// call replaces the stamp, and a settle reads the slot only when it names the
/// call the slot holds.
#[derive(Clone, Default)]
pub(crate) struct ReasoningClock {
    cell: Arc<Mutex<Option<(InferenceId, Instant)>>>,
}

// endregion: --- Types

// region:    --- ReasoningClock

impl ReasoningClock {
    /// Start `inference`'s clock, unless this call already started it.
    ///
    /// The first delta of a call is the start; every later delta of the same
    /// call keeps that instant, so the measure is the whole thinking stretch,
    /// not the gap since the last fragment delivered.
    pub(crate) fn start(&self, inference: InferenceId) {
        let mut cell = self.lock_cell();
        if cell.map(|(started, _)| started) != Some(inference) {
            *cell = Some((inference, Instant::now()));
        }
    }

    /// The time `inference` spent thinking, and forget it.
    ///
    /// `None` when the call never streamed a delta — a withheld block, or a
    /// provider that answers in one piece — so an unmeasured call reports
    /// nothing rather than a zero. A settle that names another call reads
    /// nothing and leaves that call's stamp for its own settle.
    pub(crate) fn take_elapsed(&self, inference: InferenceId) -> Option<u64> {
        let mut cell = self.lock_cell();
        let (started, at) = (*cell)?;
        if started != inference {
            return None;
        }
        *cell = None;
        Some(u64::try_from(at.elapsed().as_millis()).unwrap_or(u64::MAX))
    }

    /// The cell, recovered if a writer panicked mid-update.
    fn lock_cell(&self) -> MutexGuard<'_, Option<(InferenceId, Instant)>> {
        self.cell.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// endregion: --- ReasoningClock

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/hook/reasoning_clock.rs"]
mod reasoning_clock_test;

// endregion: --- Tests

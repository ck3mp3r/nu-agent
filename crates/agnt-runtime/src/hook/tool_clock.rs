//! The clock of one tool call.
//!
//! The rail reports how long a call took, which no record carries before the
//! settle: the clock starts when the call's started record is published and
//! stops at that call's settle. It is wall clock, so it is a producer fact — a
//! drawer never derives it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use agnt_kernel::ToolCallId;

// region:    --- Types

/// The instant each tool call started.
///
/// One call runs at a time in a turn, so one slot is enough: a start of another
/// call replaces the stamp, and a settle reads the slot only when it names the
/// call the slot holds.
#[derive(Clone, Default)]
pub(crate) struct ToolClock {
    cell: Arc<Mutex<Option<(ToolCallId, Instant)>>>,
}

// endregion: --- Types

// region:    --- ToolClock

impl ToolClock {
    /// Start `call`'s clock, unless this call already started it.
    ///
    /// A call's started record is published once; a second publish of the same
    /// call keeps the first instant, so the measure is the whole call, not the
    /// gap since the last record.
    pub(crate) fn start(&self, call: &ToolCallId) {
        let mut cell = self.lock_cell();
        if cell.as_ref().map(|(started, _)| started) != Some(call) {
            *cell = Some((call.clone(), Instant::now()));
        }
    }

    /// The time `call` took, and forget it.
    ///
    /// `None` when the call never started a clock, and when the slot holds
    /// another call — a displaced stamp is dropped, never forged. A settle that
    /// reads another call's stamp leaves it for that call's own settle.
    pub(crate) fn take(&self, call: &ToolCallId) -> Option<u64> {
        let mut cell = self.lock_cell();
        let (started, at) = cell.as_ref()?;
        if started != call {
            return None;
        }
        let elapsed = at.elapsed();
        *cell = None;
        Some(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
    }

    /// The cell, recovered if a writer panicked mid-update.
    fn lock_cell(&self) -> MutexGuard<'_, Option<(ToolCallId, Instant)>> {
        self.cell.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// endregion: --- ToolClock

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/hook/tool_clock.rs"]
mod tool_clock_test;

// endregion: --- Tests

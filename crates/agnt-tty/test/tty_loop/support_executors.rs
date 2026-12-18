//! The executor's hands as recording doubles: raw mode, the settled gate, the
//! confirmed selection, the cancel request, and the turn runner.
//!
//! Every double is a handle: the test keeps one and hands the other to the type
//! under test, so an assertion names a call the executor made rather than a
//! state it left behind. The handles are `Arc<Mutex<..>>` because a double is
//! shared between the test and the type under test.

use std::sync::{Arc, Mutex};

use agnt_kernel::PermissionRecord;

use crate::tty_loop::effect::SelectionAsk;
use crate::tty_loop::executor::{GateSettler, SelectionSink, TurnCanceller, TurnRunner};
use crate::tty_loop::msg::TurnRequest;
use crate::tty_loop::raw::RawMode;

use super::support::lock;

// region:    --- Types

/// A raw-mode switch that counts what it was asked.
///
/// The record mirrors the production bracket: one enable hides the cursor beside
/// switching the paste on, and one restore shows it beside switching the paste off
/// and the mode back. A test therefore reads the whole switch the executor made,
/// not only the mode half of it.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordingRawMode {
    state: Arc<Mutex<RawState>>,
}

#[derive(Debug, Default)]
struct RawState {
    enables: usize,
    restores: usize,
    hides: usize,
    shows: usize,
    fail_enable: bool,
    fail_restore: bool,
}

impl RecordingRawMode {
    pub(crate) fn healthy() -> Self {
        Self::default()
    }

    pub(crate) fn failing_enable() -> Self {
        let raw = Self::default();
        lock(&raw.state).fail_enable = true;
        raw
    }

    pub(crate) fn failing_restore() -> Self {
        let raw = Self::default();
        lock(&raw.state).fail_restore = true;
        raw
    }

    pub(crate) fn enables(&self) -> usize {
        lock(&self.state).enables
    }

    pub(crate) fn restores(&self) -> usize {
        lock(&self.state).restores
    }

    pub(crate) fn hides(&self) -> usize {
        lock(&self.state).hides
    }

    pub(crate) fn shows(&self) -> usize {
        lock(&self.state).shows
    }

    /// The switch the executor made, as one tuple: what the terminal was asked to
    /// do, in the order the bracket does it.
    pub(crate) fn bracket(&self) -> (usize, usize, usize, usize) {
        let state = lock(&self.state);
        (state.enables, state.hides, state.restores, state.shows)
    }
}

/// A gate that keeps the record it settled.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordingGates {
    settled: Arc<Mutex<Vec<PermissionRecord>>>,
}

impl RecordingGates {
    pub(crate) fn settled(&self) -> Vec<PermissionRecord> {
        lock(&self.settled).clone()
    }
}

/// A sink that keeps every request a confirmed row named.
#[derive(Clone, Default)]
pub(crate) struct RecordingSelections {
    applied: Arc<Mutex<Vec<SelectionAsk>>>,
}

impl RecordingSelections {
    pub(crate) fn applied(&self) -> Vec<SelectionAsk> {
        lock(&self.applied).clone()
    }
}

/// A canceller that counts the requests it was handed.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordingCancels {
    requests: Arc<Mutex<usize>>,
}

impl RecordingCancels {
    pub(crate) fn requests(&self) -> usize {
        *lock(&self.requests)
    }
}

/// A turn runner that keeps every request it was handed.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordingTurns {
    requests: Arc<Mutex<Vec<TurnRequest>>>,
}

impl RecordingTurns {
    pub(crate) fn requests(&self) -> Vec<TurnRequest> {
        lock(&self.requests).clone()
    }
}

// endregion: --- Types

// region:    --- Trait Implementations

impl RawMode for RecordingRawMode {
    fn enable(&mut self) -> Result<(), String> {
        let mut state = lock(&self.state);
        if state.fail_enable {
            return Err("the terminal refused raw mode".to_string());
        }
        state.enables += 1;
        state.hides += 1;
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        let mut state = lock(&self.state);
        if state.fail_restore {
            return Err("the terminal refused the restore".to_string());
        }
        state.shows += 1;
        state.restores += 1;
        Ok(())
    }
}

impl GateSettler for RecordingGates {
    fn settle_permission(&self, record: PermissionRecord) {
        lock(&self.settled).push(record);
    }
}

impl SelectionSink for RecordingSelections {
    fn apply(&self, ask: SelectionAsk) {
        lock(&self.applied).push(ask);
    }
}

impl TurnCanceller for RecordingCancels {
    fn request_cancel(&self) {
        *lock(&self.requests) += 1;
    }
}

impl TurnRunner for RecordingTurns {
    fn start_turn(&self, request: TurnRequest) {
        lock(&self.requests).push(request);
    }
}

// endregion: --- Trait Implementations

//! The log double: a sink that keeps every message, and stops listening on demand.

use std::sync::{Arc, Mutex};

use crate::tty_loop::executor::LoopMsgLog;
use crate::tty_loop::msg::LoopMsg;

use super::support::lock;

// region:    --- Types

/// A sink that keeps every message, and stops listening on demand.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordingLog {
    state: Arc<Mutex<LogState>>,
}

#[derive(Debug, Default)]
struct LogState {
    msgs: Vec<LoopMsg>,
    accepts: Option<usize>,
}

impl RecordingLog {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// A log that stops listening after `count` messages.
    pub(crate) fn closed_after(count: usize) -> Self {
        let log = Self::default();
        lock(&log.state).accepts = Some(count);
        log
    }

    pub(crate) fn msgs(&self) -> Vec<LoopMsg> {
        lock(&self.state).msgs.clone()
    }
}

// endregion: --- Types

// region:    --- Trait Implementations

impl LoopMsgLog for RecordingLog {
    fn deliver(&self, msg: LoopMsg) -> bool {
        let mut state = lock(&self.state);
        if state.accepts == Some(0) {
            return false;
        }
        if let Some(remaining) = state.accepts {
            state.accepts = Some(remaining - 1);
        }
        state.msgs.push(msg);
        true
    }
}

// endregion: --- Trait Implementations

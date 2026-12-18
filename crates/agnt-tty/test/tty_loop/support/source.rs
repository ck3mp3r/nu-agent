//! The scripted input source: it replays a script, then reports the terminal gone.

use std::sync::{Arc, Mutex};

use crate::tty_loop::msg::LoopMsg;
use crate::tty_loop::reader::LoopInputSource;

use super::lock;

// region:    --- Types

/// A source that replays a script, then reports the terminal gone.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScriptedSource {
    state: Arc<Mutex<SourceState>>,
}

#[derive(Debug, Default)]
struct SourceState {
    events: Vec<Option<LoopMsg>>,
    read: usize,
}

impl ScriptedSource {
    pub(crate) fn new(events: Vec<Option<LoopMsg>>) -> Self {
        let source = Self::default();
        lock(&source.state).events = events;
        source
    }

    pub(crate) fn reads(&self) -> usize {
        lock(&self.state).read
    }
}

// endregion: --- Types

// region:    --- Trait Implementations

impl LoopInputSource for ScriptedSource {
    fn read_msg(&mut self) -> Result<Option<LoopMsg>, String> {
        let mut state = lock(&self.state);
        let Some(event) = state.events.get(state.read).cloned() else {
            return Err("the terminal is gone".to_string());
        };
        state.read += 1;
        Ok(event)
    }
}

// endregion: --- Trait Implementations

//! The interactive TTY loop: one prompt line, one message channel, one effect
//! executor.
//!
//! The split is by IO. `update` and the models it folds are pure: a message in,
//! an effect and a model delta out, and nothing they do touches a terminal.
//! Everything that does touch one lives here: the reader hands the loop one
//! message per terminal event from a thread of its own, and the executor performs
//! the raw-mode bracket, starts the turn, and settles the gate. A terminal
//! library type crosses no boundary: the decode happens in the reader, so
//! `LoopMsg` carries the loop's own vocabulary and `update` never learns crossterm
//! exists.
//!
//! The crate surfaces exactly one item from here — the host entry, which is the
//! only consumer of everything below it.

// region:    --- Modules

mod blocks;
mod composer;
mod effect;
mod executor;
mod facts;
mod frame;
mod gate;
mod host;
mod model;
mod msg;
mod paint;
mod picker;
mod raw;
mod reader;
mod report;
mod selector;
mod status;
mod view;

pub use effect::SelectionAsk;
pub use executor::{SelectionSink, TurnRunner};
pub use facts::{PluginCell, SessionFacts};
pub use host::run_tty_loop;
pub use msg::{LoopPosting, TurnReport, TurnRequest};
pub use report::{AttachedSession, SwitchReport};
pub use selector::SelectorKind;
pub use status::LoopStatus;

use std::sync::{Arc, Mutex};

use agnt_render::{Theme, ThemeName};
use agnt_runtime::protocol::picker::{AgentPickerOption, ModelPickerOption};
use agnt_runtime::session::SessionInfo;

use crate::transcript_view::TranscriptView;

// endregion: --- Modules

// region:    --- Types

/// What the mode hands the loop to paint with: the drawer the session's rows are
/// planned from, the catalogs its pickers open over, and the ink its own rows are
/// drawn in.
///
/// The drawer is the session's, not a turn's: a prompt the loop dispatches
/// publishes no record of its own, so the loop folds the dispatch into this list
/// and the frame's rules place the rows around it. The turn folds its records
/// into the same list — through the same fold — so the drawer's item list holds
/// the whole session and no surface composes a gap beside it.
///
/// The theme and the colour decision are the mode's to resolve, because the loop
/// derives a few rows itself — a prompt's echo and the queue waiting behind it —
/// and a row it derives carries the bytes the drawer would have planned for it. A
/// theme the user confirms reaches the loop as the report the mode answers with,
/// so the ink moves without the catalogs being read again.
#[derive(Debug, Clone)]
pub struct LoopSurface {
    pub paint: LoopPaint,
    /// The drawer the session folds into: `None` writes, because the loop paints
    /// the rows the drawer answers and never its writer.
    pub(crate) transcript: Arc<Mutex<TranscriptView<std::io::Sink>>>,
}

/// The catalogs the pickers open over, and the ink the loop's own rows are drawn
/// in.
///
/// The theme and the colour decision are the mode's to resolve, because the loop
/// derives one block itself — the queue waiting behind the running turn — and a
/// row it derives carries the bytes the drawer would have planned for it. A theme
/// the user confirms reaches the loop as the report the mode answers with, so the
/// ink moves without the catalogs being read again.
#[derive(Debug, Clone, Default)]
pub struct LoopPaint {
    pub models: Vec<ModelPickerOption>,
    pub agents: Vec<AgentPickerOption>,
    pub sessions: Vec<SessionInfo>,
    /// The theme pool the theme picker offers: the names the render layer
    /// resolves, in the order it lists them.
    pub themes: Vec<ThemeName>,
    pub theme: Theme,
    pub use_color: bool,
}

impl LoopSurface {
    /// A surface over one session's drawer.
    pub fn new(paint: LoopPaint, transcript: Arc<Mutex<TranscriptView<std::io::Sink>>>) -> Self {
        Self { paint, transcript }
    }

    /// The drawer, locked for one fold or one answer.
    ///
    /// The loop folds its dispatches into the same list a turn folds its records
    /// into, so the two reach it through one lock and the frame is one walk.
    pub(crate) fn lock_transcript(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, TranscriptView<std::io::Sink>>, String> {
        self.transcript
            .lock()
            .map_err(|_| "the transcript drawer is poisoned".to_string())
    }
}

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/tty_loop/test.rs"]
mod test;

// endregion: --- Tests

//! The loop's state machine: one message in, an effect and a model delta out.
//!
//! The update is pure. It reads no terminal, holds no writer and awaits nothing:
//! every answer that would be an action is an [`Effect`](super::Effect) the
//! executor performs, which is what makes this a table test and leaves one
//! function in the crate that touches the world.
//!
//! The precedence is the TUI's: an open gate owns the keyboard, then an open info
//! panel, then the open selector, then the prompt line. A gate stays answerable while
//! a turn runs because the gate arm is read before the lock — the same reason the TUI's
//! card keys survive its input lock.
//!
//! Ctrl-C is the one key the whole loop answers: it runs the quit confirmation's
//! chain, so a gate answers it before a selector, a selector before an armed
//! confirmation, and an armed confirmation before the draft. One press, one
//! action — the TUI's guard, mirrored onto the surfaces this loop has.
//!
//! `Esc` is the prompt line's own chain, and it has two arms the line's draft does
//! not: an open rail folds first, and a turn that owns the line answers the press
//! behind it with the cancel gesture. The gesture's whole memory is one transient
//! line — an arm is the message it drew, and a stop marker outlives the turn it
//! stopped — so no state here can disagree with the row a user reads.

// region:    --- Modules

mod accessors;
mod cancel;
mod gate;
mod keys;
mod line;
mod note;
mod open;
mod panel;
mod rails;
mod session;
mod state;
mod submit;
mod turn;
mod update;

pub(crate) use panel::{McpToggle, Overlay, PanelData, PanelState};
pub(crate) use state::LoopModel;

// endregion: --- Modules

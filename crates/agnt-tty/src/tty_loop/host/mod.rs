//! The loop host: read a message, fold it, perform the effect, paint the block.
//!
//! The cycle is Bubble Tea's, stated in this workspace's terms: the loop owns one
//! channel, one model and one writer; `update` decides, the executor performs, and
//! the host paints what the new state says. The host is the only reader of the
//! channel and the only writer of the surface, so a paint is one function and a
//! repaint happens exactly once per message.
//!
//! The terminal is bracketed around the loop rather than around each read: raw
//! mode is entered before the first message and given back on every way out —
//! `Quit`, a failed channel, or the end of the surface.
//!
//! The host's parts sit in topical submodules below this one: `entry` for the call
//! that wires the mode's hands to the loop, `state` for what the host holds and the
//! ink it draws in, `cycle` for the read-fold-paint turn, `boot` for the opening
//! banner, `frames` for the rows written above the live region and the resize that
//! rewrites them, and `tick` for the beat a silent running turn paints on.

// region:    --- Modules

mod boot;
mod cycle;
mod entry;
mod frames;
mod state;
mod tick;

pub use entry::run_tty_loop;
pub(crate) use state::LoopHost;

// endregion: --- Modules

// region:    --- Types

/// The width a surface reports before the terminal answered a resize.
pub(super) const FALLBACK_COLUMNS: u16 = 120;

/// The height a surface reports before the terminal answered a resize.
pub(super) const FALLBACK_ROWS: u16 = 40;

// endregion: --- Types

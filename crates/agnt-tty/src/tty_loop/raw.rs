//! Raw mode, as the loop's life is bracketed by it.
//!
//! The TUI's platform seam in this surface's terms: a trait the executor holds so
//! the bracket is a test with no terminal, and one implementation over the
//! process terminal. A terminal left in raw mode outlives the surface that put it
//! there, so the pair is ordered around the loop: enable before the first read,
//! restore on the way out, whatever the way out was.
//!
//! The cursor travels with the same switch, as it does in the TUI: a blinking
//! block parked on the frame's last row reads as content, so the loop hides it on
//! the way in and shows it on the way out. `restore` shows it first — before the
//! paste switch and before the mode — because a restore that fails at raw mode
//! still leaves the user a cursor.

use std::io::{self, Write};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use crossterm::{execute, terminal};

// region:    --- Types

/// The terminal's raw-mode state, as the loop switches it.
pub(crate) trait RawMode {
    /// Put the terminal in raw mode, with bracketed paste on and the cursor hidden.
    ///
    /// Bracketed paste belongs to the same switch: the terminal reports a paste
    /// as one event only while it is asked to bracket one, and the reader's
    /// `LoopMsg::Paste` depends on that. The cursor is hidden here for the same
    /// reason — it is one switch over one terminal, and the frame is the only thing
    /// on it that should move.
    fn enable(&mut self) -> Result<(), String>;

    /// Give the terminal back: the cursor, then bracketed paste, then the cooked
    /// mode the user's shell expects.
    fn restore(&mut self) -> Result<(), String>;
}

/// The process terminal, switched through crossterm.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct TerminalRawMode;

// endregion: --- Types

// region:    --- Trait Implementations

impl RawMode for TerminalRawMode {
    fn enable(&mut self) -> Result<(), String> {
        terminal::enable_raw_mode().map_err(|err| format!("raw mode: {err}"))?;
        // The cursor last, the mirror of `restore`: a switch that fails on the paste
        // leaves the cursor where the user can see it rather than hidden behind a
        // bracket the executor will never undo.
        let mut out = io::stdout();
        execute!(out, EnableBracketedPaste, Hide)
            .and_then(|()| out.flush())
            .map_err(|err| format!("the paste switch and the cursor: {err}"))
    }

    fn restore(&mut self) -> Result<(), String> {
        // The cursor first: a restore that fails on the paste switch or on the
        // mode still leaves the user a cursor to type with.
        let mut out = io::stdout();
        execute!(out, Show, DisableBracketedPaste)
            .and_then(|()| out.flush())
            .map_err(|err| format!("the cursor and the paste switch: {err}"))?;
        terminal::disable_raw_mode().map_err(|err| format!("raw mode: {err}"))
    }
}

// endregion: --- Trait Implementations

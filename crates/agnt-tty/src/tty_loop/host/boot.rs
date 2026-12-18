//! The session's opening frame: the banner the pane opens with, and the repaint a
//! new session takes the pane back for.

// region:    --- Modules

use std::io::Write;

use agnt_render::transcript::entry::STARTUP_LOGOS;

use crate::tty_loop::view::view_boot_banner;

use super::LoopHost;

// endregion: --- Modules

// region:    --- Support

impl<W: Write> LoopHost<W> {
    /// Repaint the session's opening frame in a pane holding nothing else.
    ///
    /// `/new` is the one message that empties the pane: the transcript the departed
    /// session filled is no longer what this surface shows, so the region is stood back
    /// on the pane's first row — its tail is what the viewport held, and none of it
    /// belongs to the session that arrived — and the opening banner is painted there.
    /// The rows already scrolled past the pane's top are the terminal's scrollback, and
    /// the surface never touches that.
    pub(super) fn restart_pane(&mut self) -> Result<(), String> {
        self.frame.home();
        self.paint_boot()
    }

    /// Paint the session's first frame: the startup banner, once, above where the
    /// live block will stand.
    ///
    /// The banner is never part of the live block, so no repaint of the frame
    /// touches it; it scrolls into history exactly as a settled turn's rows do.
    /// The frame opens on the pane's first row, so this first erase takes the
    /// viewport the surface now owns; what the shell had already scrolled off is
    /// the terminal's scrollback, and the surface never touches that.
    /// The pool's first row is the logo this surface opens with: the TUI draws one
    /// at random, and `agnt-tty` carries no generator — with a one-row pool the
    /// choice is unobservable either way.
    ///
    /// The banner is centered in the columns the pane gives its content and its rows
    /// stand on the pane's own first column, as the TUI centers the boot chrome it plans
    /// and paints inside the same inset.
    pub(super) fn paint_boot(&mut self) -> Result<(), String> {
        let Some(logo) = STARTUP_LOGOS.first() else {
            return Ok(());
        };
        let columns = self.model.columns();
        let banner = view_boot_banner(logo, columns, self.ink());
        self.erase_region()?;
        self.write_rows(&banner)
    }
}

// endregion: --- Support

//! The live region as the host tracks it: an absolute pane row, the pane's height,
//! and the rows the viewport held outside the region.
//!
//! The origin is what makes the paint count-free. A repaint jumps to the row the
//! region's first row stands on and clears down from there, so nothing the host
//! stores can disagree with what the terminal holds — a reflow, a scroll, or a write
//! the host did not make moves the rows, and the erase still lands on them. The one
//! input that moves the origin is the pane's own height, which the terminal reports
//! and the host's `Resize` message carries.

use super::paint::{erase_to, origin_below, origin_live};

// region:    --- Types

/// The live region as the host tracks it: an absolute pane row, the pane's height,
/// and the rows the viewport held outside the region.
pub(super) struct PaneFrame {
    /// The absolute pane row the live region's first row stands on.
    origin_row: usize,
    /// The terminal's height, as the last resize reported it.
    pane_rows: usize,
    /// The last rows the viewport held outside the live region — the banner and
    /// the settled frames — so a resize can rewrite what the user last saw.
    tail: Vec<String>,
}

// endregion: --- Types

// region:    --- Constructors

impl PaneFrame {
    /// A frame on the first row of a `pane_rows`-tall pane, with nothing printed
    /// beside the live region yet.
    pub(super) fn new(pane_rows: u16) -> Self {
        Self {
            origin_row: 1,
            pane_rows: usize::from(pane_rows.max(1)),
            tail: Vec::new(),
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl PaneFrame {
    /// The bytes that erase the live region.
    pub(super) fn erase(&self) -> String {
        erase_to(self.origin_row)
    }

    /// Stand the region back on the pane's first row, holding nothing above it.
    ///
    /// The one message that empties the pane is a session move: what the viewport held
    /// was the departed session's transcript, so the erase from the pane's first row is
    /// the whole of it, and the pane's scrollback — the rows above its top — is the
    /// terminal's and stays.
    pub(super) fn home(&mut self) {
        self.origin_row = 1;
        self.tail.clear();
    }

    /// Take the pane's new height and answer the rows the viewport held.
    ///
    /// The viewport starts empty, so the live region starts on its first row
    /// again. What is left to rewrite is the tail, bounded to the pane: a pane
    /// cannot hold more rows than it is tall, and the rows beyond its height are
    /// the ones the terminal already scrolled off.
    pub(super) fn resize(&mut self, pane_rows: u16) -> Vec<String> {
        self.pane_rows = usize::from(pane_rows.max(1));
        self.origin_row = 1;
        let keep = self.pane_rows.min(self.tail.len());
        self.tail.drain(..self.tail.len() - keep);
        self.tail.clone()
    }

    /// Move the live region down by the rows just written above it.
    pub(super) fn advance(&mut self, written: usize) {
        self.origin_row = origin_below(self.origin_row, written, self.pane_rows);
    }

    /// Place the live region where the block just painted left it.
    pub(super) fn place(&mut self, rows: usize) {
        self.origin_row = origin_live(self.origin_row, rows, self.pane_rows);
    }

    /// Keep `block` as what the viewport now holds above the live region.
    pub(super) fn hold(&mut self, block: &str) {
        self.tail.extend(block.split('\n').map(str::to_string));
        let excess = self.tail.len().saturating_sub(self.pane_rows);
        self.tail.drain(..excess);
    }
}

// endregion: --- Methods

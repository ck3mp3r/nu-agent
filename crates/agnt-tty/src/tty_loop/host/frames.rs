//! The frames: the finished rows written above the live region, the live block
//! itself, and the resize that rewrites what the viewport held.

// region:    --- Modules

use std::io::Write;

use crate::tty_loop::paint::{CLEAR_VIEWPORT, block_bytes, block_rows};
use crate::tty_loop::view::{inset, view_live_block};

use super::LoopHost;

// endregion: --- Modules

// region:    --- Support

impl<W: Write> LoopHost<W> {
    /// Write finished rows above the live region.
    ///
    /// Every row a view or the drawer answers is a row of the pane, so it stands on the
    /// pane's own first column: the inset is applied here, once, where the rows meet the
    /// surface — the drawer plans them at the width the pane gives its content.
    pub(super) fn paint_rows(&mut self, rows: &[String]) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        self.erase_region()?;
        let columns = self.model.columns();
        let block = rows
            .iter()
            .map(|row| inset(row, columns))
            .collect::<Vec<_>>()
            .join("\n");
        self.write_rows(&block)
    }

    /// Repaint the block the current state draws: the queue and the one block that stands
    /// in the composer's place — the gate's card, an open picker's table, an open panel, or
    /// the framed composer — with the status line and the band under it.
    ///
    /// The region is erased from its own first row and the block is written there, so a
    /// repaint replaces the previous frame instead of standing under it. The erase is a
    /// jump to the row the region's first row stood on and a clear down, which is the union
    /// of what the previous block and this one cover: nothing below the row is left standing,
    /// so a block that shrank — an overlay closing — leaves no residue above the status tail,
    /// and a block that grew over the pane's bottom is carried back up by the frame's own
    /// place rule, with its bottom row pinned. The block is written without a trailing line
    /// feed: the cursor ends on its last row, which is the row the frame's rule leaves the
    /// region standing on.
    pub(super) fn paint_live(&mut self) -> Result<(), String> {
        let block = self.live_block();
        let rows = block_rows(&block, self.model.columns());
        self.erase_region()?;
        self.writer
            .write_all(block_bytes(&block).as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|err| format!("the paint failed: {err}"))?;
        self.frame.place(rows);
        Ok(())
    }

    /// Rewrite what the viewport held at the width and height the resize named.
    ///
    /// The screen is cleared from its own first row, so the viewport starts empty
    /// and the live region starts at its top again. The rows the pane held are then
    /// written back: they are what the user last saw, and the fresh frame follows
    /// them. The rows past the new height already scrolled off and stay in the
    /// terminal's scrollback, where the reflow left them.
    pub(super) fn reflow(&mut self, pane_rows: u16) -> Result<(), String> {
        let tail = self.frame.resize(pane_rows);
        let mut out = String::from(CLEAR_VIEWPORT);
        if !tail.is_empty() {
            let block = tail.join("\n");
            let written = block_rows(&block, self.model.columns());
            out.push_str(&block_bytes(&block));
            out.push_str("\r\n");
            self.frame.advance(written);
        }
        self.writer
            .write_all(out.as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|err| format!("the paint failed: {err}"))
    }

    /// Erase the live region: one jump to its own first row, then a clear down.
    pub(super) fn erase_region(&mut self) -> Result<(), String> {
        let erase = self.frame.erase();
        self.writer
            .write_all(erase.as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|err| format!("the paint failed: {err}"))
    }

    /// Write `block` above the live region and move the region past it.
    ///
    /// The trailing carriage return and line feed leave the cursor on the row the
    /// region now starts on. A block that ran past the pane's bottom scrolled the
    /// pane with it, and the frame's rule names the row the scroll left visible.
    pub(super) fn write_rows(&mut self, block: &str) -> Result<(), String> {
        let mut bytes = block_bytes(block);
        bytes.push_str("\r\n");
        self.writer
            .write_all(bytes.as_bytes())
            .and_then(|()| self.writer.flush())
            .map_err(|err| format!("the paint failed: {err}"))?;
        self.frame.advance(block_rows(block, self.model.columns()));
        self.frame.hold(block);
        Ok(())
    }

    /// The block the current state draws: the view composes it, and this host writes
    /// it where the frame stands.
    fn live_block(&self) -> String {
        view_live_block(
            &self.model,
            self.model.columns(),
            self.ink(),
            self.started_at.elapsed().as_millis(),
        )
    }
}

// endregion: --- Support

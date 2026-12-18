//! The host as the loop holds it: one writer, one channel, one model, one region.
//!
//! The fields are `pub(super)`: the cycle that reads the messages and the frames it
//! writes them through are the host's own submodules.

// region:    --- Modules

use std::io::Write;
use std::time::Instant;

use crossterm::terminal;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::LoopSurface;
use crate::tty_loop::frame::PaneFrame;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::LoopMsg;
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::report::SwitchReport;

use super::{FALLBACK_COLUMNS, FALLBACK_ROWS};

// endregion: --- Modules

// region:    --- Types

/// The loop as the host owns it: one writer, one channel, one model, one region.
pub(crate) struct LoopHost<W> {
    pub(super) writer: W,
    pub(super) messages: std::sync::mpsc::Receiver<LoopMsg>,
    pub(super) model: LoopModel,
    /// The drawer the session's rows are planned from, and the ink the loop draws
    /// its own rows in — the queue waiting behind the running turn.
    pub(super) surface: LoopSurface,
    /// Where the live region stands, and what the viewport held beside it.
    pub(super) frame: PaneFrame,
    /// The clock the live tail's running glyphs animate at: the loop's own, because
    /// the rows it keeps live are drawn here rather than handed over drawn.
    pub(super) started_at: Instant,
}

// endregion: --- Types

// region:    --- Constructors

impl<W: Write> LoopHost<W> {
    /// A host over `writer`, reading the messages `inbox` delivers, painting what the
    /// mode's catalogs and ink say.
    pub(crate) fn new(
        writer: W,
        inbox: std::sync::mpsc::Receiver<LoopMsg>,
        surface: LoopSurface,
    ) -> Self {
        Self::from_size(writer, inbox, surface, columns(), rows())
    }

    /// A host over `writer` on a surface of exactly `columns` by `rows` cells, reading
    /// the messages `inbox` delivers and painting what the mode's catalogs and ink say.
    ///
    /// The size is the one thing a run cannot state for itself: it is measured from the
    /// terminal the loop runs on, so the same run paints different bytes in a different
    /// pane. Naming it here is what lets a caller hold the surface still, and [`new`](Self::new)
    /// is the same constructor with the terminal's own answer.
    pub(crate) fn from_size(
        writer: W,
        inbox: std::sync::mpsc::Receiver<LoopMsg>,
        surface: LoopSurface,
        columns: u16,
        rows: u16,
    ) -> Self {
        let paint = &surface.paint;
        let pools = PickerPools::new(&paint.models, &paint.agents, &paint.sessions, &paint.themes);
        Self {
            writer,
            messages: inbox,
            model: LoopModel::new(columns, pools),
            surface,
            frame: PaneFrame::new(rows),
            started_at: Instant::now(),
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl<W: Write> LoopHost<W> {
    /// The ink the loop's own rows are drawn in.
    pub(super) fn ink(&self) -> &LoopPaint {
        &self.surface.paint
    }

    /// Move the loop's ink to the theme a switch report names.
    ///
    /// The paint is the loop's own: the mode persists the preference and answers
    /// with the theme now active, and the block this surface derives itself — the
    /// queue behind the running turn — paints in it from here on. A report that
    /// applied nothing leaves the ink where it was. The drawer keeps its own ink:
    /// the transcript's rows are planned once and the drawer is the one that plans
    /// them.
    pub(super) fn adopt_theme(&mut self, report: &SwitchReport) {
        if let SwitchReport::Theme(Ok(theme)) = report {
            let theme = agnt_render::Theme::from(&theme.resolve());
            self.surface.paint.theme = theme;
            if let Ok(mut drawer) = self.surface.lock_transcript() {
                drawer.set_theme(theme);
            }
        }
    }
}

// endregion: --- Methods

// region:    --- Support

/// The terminal's width, or the fallback a surface without one keeps.
fn columns() -> u16 {
    terminal::size().map_or(FALLBACK_COLUMNS, |(columns, _)| columns)
}

/// The terminal's height, or the fallback a surface without one keeps.
fn rows() -> u16 {
    terminal::size().map_or(FALLBACK_ROWS, |(_, rows)| rows)
}

// endregion: --- Support

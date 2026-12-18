//! What the loop's state answers: the surfaces it holds open and the facts it draws.
//!
//! Every accessor is a reading of one field, and the readings that walk a list — the
//! live tail's rows and the palette's commands — are the model's because the data they
//! walk is.

// region:    --- Modules

use agnt_render::transcript::render::{FamilyRender, RowContext};

use crate::transcript_view::{TailEntry, live_rows};
use crate::tty_loop::LoopPaint;
use crate::tty_loop::composer::ComposerModel;
use crate::tty_loop::gate::GateModel;
use crate::tty_loop::selector::{SelectorModel, SelectorOption};
use crate::tty_loop::status::{LoopStatus, StatsBand};

use super::LoopModel;
use super::rails::is_rail;

// endregion: --- Modules

// region:    --- Accessors

impl LoopModel {
    pub(crate) fn composer(&self) -> &ComposerModel {
        &self.composer
    }

    pub(crate) fn selector(&self) -> Option<&SelectorModel> {
        self.selector.as_ref()
    }

    pub(crate) fn gate(&self) -> Option<&GateModel> {
        self.gate.as_ref()
    }

    pub(crate) fn columns(&self) -> u16 {
        self.columns
    }

    /// The identity pair the status line draws, as the mode reported it.
    pub(crate) fn status(&self) -> &LoopStatus {
        &self.status
    }

    /// Whether the render-stats band paints under the status line.
    pub(crate) fn stats_visible(&self) -> bool {
        self.stats_visible
    }

    /// The counters that band reports: the session's facts this loop holds, and the
    /// two counts it keeps beside them.
    pub(crate) fn stats_band(&self) -> StatsBand {
        let live = self
            .tail
            .iter()
            .filter(|block| block.entry.is_some())
            .count();
        self.status.band(self.composer.queue().count(), live)
    }

    /// The rows of the running turn's fold that are still growing, drawn at this
    /// surface's width with the rails the user opened.
    ///
    /// The tail is the frame plan's blocks — the entries and the boundary rows the
    /// rules placed between them — so the rows are the plan's own. The one thing
    /// this surface re-shapes is a rail it has open: an entry's block grows by its
    /// reasoning text and everything under it moves, which is a row count, never a
    /// gap.
    pub(crate) fn stream_rows(
        &self,
        columns: u16,
        paint: &LoopPaint,
        now_millis: u128,
    ) -> Vec<String> {
        live_rows(
            &self.tail_blocks(columns, now_millis),
            usize::from(columns),
            paint.use_color,
            &paint.theme,
        )
    }

    /// The tail's blocks with every rail this surface has open re-shaped.
    ///
    /// A closed rail is the plan's row set unchanged, and a boundary block is the
    /// rules' alone: neither is measured again.
    fn tail_blocks(&self, columns: u16, now_millis: u128) -> Vec<TailEntry> {
        let width = usize::from(columns).max(1);
        self.tail
            .iter()
            .map(|block| {
                let Some(entry) = &block.entry else {
                    return block.clone();
                };
                if !is_rail(entry) || !self.expanded.contains(&block.index) {
                    return block.clone();
                }
                TailEntry {
                    index: block.index,
                    entry: Some(entry.clone()),
                    rows: entry.rows(&RowContext::new(width, true, now_millis)),
                }
            })
            .collect()
    }

    /// The palette's rows: the commands the `/help` block lists, drawn from the
    /// pool the loop already holds.
    pub(crate) fn command_rows(&self) -> Vec<SelectorOption> {
        self.pools.command_rows()
    }
}

// endregion: --- Accessors

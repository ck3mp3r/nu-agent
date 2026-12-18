//! Compaction domain: the sweep's own bookkeeping.
//!
//! The block's rows are the record fold's — the call line and the summary it
//! streams. What stays here is the surface's list of sweeps in flight, so a
//! session boundary can tell whether one still owns a row it must settle.

use super::StatusState;
use super::{CompactionLine, CompactionStatus};

/// The source label a compaction row carries when the record names no source.
///
/// A replayed completion is the case: the store persists the summary, not where
/// the sweep came from, so the drawer names the row `history`. A live one reads
/// `auto` or `slash`. The label belongs to the drawer, and this is the drawer
/// saying which row it is drawing.
pub(crate) const HISTORY_SOURCE_LABEL: &str = "history";

/// Compaction-domain state extracted from `AppState`: the compaction block
/// rows tracked per source.
#[derive(Debug, Clone, Default)]
pub struct CompactionState {
    pub(crate) blocks: Vec<CompactionLine>,
}

impl CompactionState {
    /// Fold a `CompactionStarted` record. Returns whether the TUI changed.
    pub fn started(&mut self, source: &str) -> bool {
        self.start_block(source);
        true
    }

    /// Fold a `CompactionSummaryChunk` record: the block the fold streams into
    /// is already open, so this only keeps the surface's own list current.
    pub fn summary_chunk(&mut self, source: &str) -> bool {
        self.start_block(source);
        true
    }

    /// Fold a `CompactionCompleted` record: settle the sweep's bookkeeping and
    /// the display it leaves behind.
    ///
    /// The context was freed, so the displayed token share is retired until the
    /// next usage record reports the new total.
    pub fn completed(&mut self, status: &mut StatusState, source: &str) -> bool {
        self.ensure_block(source);
        self.finish_block(source, CompactionStatus::Done);
        status.message.clear();
        status.tokens.latest_total_tokens = None;
        true
    }

    /// Fold a `CompactionFailed` record: close the block's bookkeeping.
    pub fn failed(&mut self, status: &mut StatusState, source: &str) -> bool {
        self.start_block(source);
        self.finish_block(source, CompactionStatus::Failed);
        status.message.clear();
        true
    }

    /// Fold an `Uncompacted` record: the newest compaction was undone, so the
    /// sweep's own bookkeeping closes.
    pub fn uncompacted(&mut self, status: &mut StatusState, source: &str) -> bool {
        self.finish_block(source, CompactionStatus::Done);
        status.message.clear();
        true
    }

    pub(crate) fn start_block(&mut self, source: &str) {
        self.ensure_block(source);
    }

    /// Record the source's in-progress block once.
    fn ensure_block(&mut self, source: &str) {
        if self
            .blocks
            .iter()
            .any(|item| item.source == source && item.status == CompactionStatus::InProgress)
        {
            return;
        }
        self.blocks.push(CompactionLine {
            source: source.to_string(),
            status: CompactionStatus::InProgress,
        });
    }

    /// Move the compaction block's bookkeeping to `status`.
    ///
    /// The block is found by source, never by index: a cap eviction between
    /// start and finish shifts every index, and the scan still holds the row.
    pub(crate) fn finish_block(&mut self, source: &str, status: CompactionStatus) {
        if let Some(item) = self
            .blocks
            .iter_mut()
            .rev()
            .find(|item| item.source == source && item.status == CompactionStatus::InProgress)
        {
            item.status = status;
        }
    }

    pub fn in_progress(&self) -> bool {
        self.blocks
            .iter()
            .any(|item| item.status == CompactionStatus::InProgress)
    }

    /// Return the display state to rest: the blocks listed here describe rows
    /// a transcript clear dropped, so no sweep is left running for a surface
    /// that no longer shows their rows.
    pub(crate) fn clear(&mut self) {
        self.blocks.clear();
    }
}

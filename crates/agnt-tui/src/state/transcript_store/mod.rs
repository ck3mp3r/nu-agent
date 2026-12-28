//! Transcript store: the entry list, the streaming cursors, and the deferred
//! measure a streamed fold leaves for the frame.
//!
//! The streaming cursors ([`TranscriptStore::assistant_stream_start`] and
//! [`TranscriptStore::summary_stream_start`]) are indices into
//! [`TranscriptStore::entries`], so they live here: every entry push can
//! trigger cap eviction, and eviction shifts both cursors in one place
//! (see [`TranscriptStore::shift_indices_after_eviction`]). The LLM,
//! compaction, and turn domain reducers decide when the cursors are set,
//! truncated, and cleared; the store owns their storage and the eviction
//! bookkeeping.
//!
//! `push_entry` is the store's sole push API. The render loop reads entries
//! directly: the height index measures each entry through the TUI backend and
//! answers the frame plan, and the pane paints the plan's blocks. The index itself
//! lives in [`memo`], and the plan is the store's only geometry.

// region:    --- Modules

mod list;
mod measure;
mod memo;
mod reasoning;
mod rows;
mod version;

use memo::MeasureMemo;
use version::Versions;

pub(crate) use version::EntryVersion;

// endregion: --- Modules

use agnt_render::planner::FramePlan;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::{ContentKind, Display, replay_line_text};
use agnt_runtime::protocol::events::InferenceId;

const MAX_TRANSCRIPT_ENTRIES: usize = 2000;

/// Transcript entry storage shared by every domain reducer. Every mutation
/// keeps the height index in lockstep (measuring only the entry it touches);
/// eviction shifts the streaming cursors.
///
/// The height index agrees with the rendered output by construction because it
/// measures through the same backend the pane paints with, and that measure
/// reads no theme data: a live theme switch cannot desynchronise scroll math.
#[derive(Debug, Clone, Default)]
pub struct TranscriptStore {
    pub(crate) entries: Vec<TranscriptEntry>,
    pub(super) memo: MeasureMemo,
    /// The frame the pane paints, the scroll math measures, and a click resolves
    /// against: one block per entry and one per spacer the manager's rules owe.
    /// Rebuilt from the memo whenever the memo moves ([`Self::rebuild_plan`]), so
    /// the plan and the memo cannot disagree about a row.
    frame_plan: FramePlan,
    pub(crate) memo_width: Option<usize>,
    pub(crate) assistant_stream_start: Option<usize>,
    /// The completion call the open streamed block belongs to. Set whenever a
    /// chunk or a start record names a call, and cleared when the block closes.
    pub(crate) assistant_stream_inference: Option<InferenceId>,
    /// Where the open reasoning rail sits in `entries`, and the call it belongs
    /// to. The rail is one entry for a call's whole reasoning, so the settle
    /// morphs it in place; the cursor is what a retry's discard truncates back
    /// to.
    pub(crate) reasoning_stream_start: Option<usize>,
    pub(crate) reasoning_stream_inference: Option<InferenceId>,
    /// The ids of the rails the user opened. Selection state, keyed by entry
    /// identity: a rail the user never touched stays collapsed, and no toggle
    /// touches another rail.
    pub(super) expanded_rails: std::collections::HashSet<u64>,
    pub(crate) summary_stream_start: Option<usize>,
    /// Lifetime count of entries dropped by the transcript cap. The reducer
    /// takes the delta across one event to shift the domain `block_index`
    /// bookkeeping, so no push site has to thread an evicted out-param.
    evicted_total: usize,
    /// The entries a fold or a push left stale: the paint path re-measures them
    /// once per frame ([`TranscriptStore::ensure_memo`]), so a burst of
    /// chunks costs one measurement per painted frame — and none in the fold.
    stale_entries: std::collections::VecDeque<usize>,
    last_remeasure_index: Option<usize>,
    /// Lifetime count of single-entry re-measures: what the throttle saves is
    /// the difference between this count and the number of folds.
    remeasured_total: usize,
    /// Milliseconds and calls the measure path has spent re-measuring a displaced
    /// stale entry, and the diff matcher has spent projecting the streamed text:
    /// the two per-arm costs that run inside a measure or a gate read, never
    /// inside a fold step. The stream arm reports their deltas.
    remeasure_millis: u128,
    remeasure_calls: u64,
    diff_gate_millis: u128,
    diff_gate_calls: u64,
    /// One cache identity per entry, parallel to `entries`: eviction drains it
    /// with the entries, so a survivor keeps the identity it was pushed with.
    versions: Versions,
    /// Painted frames that read the index so far. The streamed fold compares it
    /// to run its whole-text projection at most once per paint window.
    measure_epoch: usize,
    /// The diff matcher's last answer for the open streamed block, and the epoch
    /// it was computed in. Cleared when the block is re-keyed or closed.
    diff_gate: Option<DiffGate>,
}

impl TranscriptStore {
    /// Push one entry for a surface that owns its own cap bookkeeping. This is
    /// the store's sole push API. The store holds content only — separator rows
    /// are a rendering concern decided by [`agnt_render::LayoutPlanner`] at
    /// render time, not insertion time. Returns the number of entries evicted by
    /// the cap enforcement (0 when nothing was evicted) so the caller can shift
    /// its `block_index` bookkeeping by that amount.
    ///
    /// The entry's widget projection waits for the frame that paints it
    /// (`Self::ensure_memo`): the fold arm that pushes a big tool
    /// result must not pay for wrapping its body.
    pub fn push_entry(&mut self, entry: TranscriptEntry) -> usize {
        self.insert_entry(entry);
        self.enforce_transcript_cap()
    }

    /// Push one entry without touching the cap.
    ///
    /// The record fold appends through this: a fold step may push more than one
    /// entry, and the cap is enforced once when the step returns, so every index
    /// the step wrote names the same coordinates the shift is applied to.
    pub(crate) fn insert_entry(&mut self, entry: TranscriptEntry) {
        self.entries.push(entry);
        self.versions.push();
        self.defer_pushed_entry();
    }

    /// The diff matcher's answer for the open block in the current paint window.
    ///
    /// `None` means this window has not asked yet, so the caller projects the
    /// text once and records the answer with [`Self::set_diff_gate`]. A window
    /// is one painted frame: every later fold in the same frame reuses the
    /// answer, and the frame that reads the index reopens the question.
    pub(crate) fn diff_gate(&self) -> Option<bool> {
        let gate = self.diff_gate?;
        (gate.epoch == self.measure_epoch).then_some(gate.repeats)
    }

    /// Record the diff matcher's answer for the current paint window.
    pub(crate) fn set_diff_gate(&mut self, repeats: bool) {
        self.diff_gate = Some(DiffGate {
            epoch: self.measure_epoch,
            repeats,
        });
    }

    /// Forget the diff matcher's answer: the block it described has closed.
    pub(crate) fn reset_diff_gate(&mut self) {
        self.diff_gate = None;
    }

    /// The comparison lines of the nearest tool entry's displayed diff.
    ///
    /// The walk runs in reverse and stops at the nearest tool entry, so a
    /// message between the call and the stream does not blind the matcher — and
    /// a tool entry that shows no diff ends the walk with `None`, because the
    /// nearest entry is the reference and it carries nothing. Only typed
    /// `ContentKind::Diff` sections contribute; the lines go through the owner's
    /// comparison grammar ([`replay_line_text`]), the same one a projected row
    /// uses, so the two sides of the comparison agree by construction.
    pub(crate) fn nearest_tool_diff_lines(&self) -> Option<Vec<String>> {
        let display = self.entries.iter().rev().find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool.result.as_ref().or(tool.preview.as_ref())),
            _ => None,
        })?;
        let display = display?;

        let lines = display
            .sections
            .iter()
            .filter(|section| matches!(section.kind, ContentKind::Diff { .. }))
            .flat_map(|section| section.content.lines())
            .map(replay_line_text)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>();

        (!lines.is_empty()).then_some(lines)
    }

    /// Set the preview on the tool entry at `index` in place. The entry keeps
    /// its identity, so no companion entry is pushed; the entry joins the
    /// pending set and the frame that paints it measures it — the fold pays
    /// nothing. Returns whether the entry is a tool entry.
    pub(crate) fn set_tool_preview_at(&mut self, index: usize, preview: Display) -> bool {
        let Some(TranscriptEntry::Tool(tool)) = self.entries.get_mut(index) else {
            return false;
        };
        tool.preview = Some(preview);
        self.bump_revision(index);
        self.mark_stale(index);
        true
    }

    /// Move entry `index`'s content revision, so no rows parked for its previous
    /// content are served again. The id stays, so the entry's parked canvas is
    /// replaced rather than accumulated.
    ///
    /// Every mutation site reaches this through the list's `entry_mut`, and a
    /// status stamped behind the store's back through this method directly.
    pub(crate) fn bump_revision(&mut self, index: usize) {
        self.versions.bump(index);
    }

    /// The cache identity of entry `index`: its stable id and current revision.
    pub(crate) fn entry_version(&self, index: usize) -> Option<EntryVersion> {
        self.versions.get(index)
    }

    /// Mark the height index stale — the next `rebuild_memo` must
    /// re-measure. Called when the width changes (the resize site); in-place
    /// entry mutations re-measure through `remeasure_entry_at` instead.
    pub(crate) fn invalidate_memo(&mut self) {
        self.memo_width = None;
    }

    /// Whether the plan is valid for `width`: the memo was measured at this width,
    /// and it covers every entry the store holds.
    pub(crate) fn memo_valid(&self, width: usize) -> bool {
        self.memo_width == Some(width)
            && self.memo.metrics.len() == self.entries.len()
            && self.memo.head_columns.len() == self.entries.len()
    }

    /// Enforce the transcript entry cap: drain the oldest overflow entries,
    /// prune their expansion ids, and shift the streaming cursors. Returns the
    /// evicted count.
    pub(crate) fn enforce_transcript_cap(&mut self) -> usize {
        let overflow = self.entries.len().saturating_sub(MAX_TRANSCRIPT_ENTRIES);
        if overflow > 0 {
            let dropped: Vec<u64> = (0..overflow)
                .filter_map(|index| self.versions.get(index))
                .map(|version| version.id)
                .collect();
            self.entries.drain(..overflow);
            self.versions.drain(overflow);
            for id in dropped {
                self.expanded_rails.remove(&id);
            }
            self.evicted_total = self.evicted_total.saturating_add(overflow);
            self.shift_indices_after_eviction(overflow);
            if self.memo_width.is_some() {
                let drained = overflow.min(self.memo.metrics.len());
                self.memo.metrics.drain(..drained);
                let heads_drained = drained.min(self.memo.head_columns.len());
                self.memo.head_columns.drain(..heads_drained);
                self.rebuild_plan();
            }
        }
        overflow
    }

    pub(crate) fn shift_indices_after_eviction(&mut self, evicted_count: usize) {
        if evicted_count == 0 {
            return;
        }

        self.assistant_stream_start = self.assistant_stream_start.and_then(|n| {
            if n >= evicted_count {
                Some(n - evicted_count)
            } else {
                None
            }
        });

        self.summary_stream_start = self.summary_stream_start.and_then(|n| {
            if n >= evicted_count {
                Some(n - evicted_count)
            } else {
                None
            }
        });

        self.reasoning_stream_start = self.reasoning_stream_start.and_then(|n| {
            if n >= evicted_count {
                Some(n - evicted_count)
            } else {
                None
            }
        });

        // The pending marks address entries by index, so each follows the entry
        // it names — and drops when that entry was evicted.
        self.stale_entries = self
            .stale_entries
            .drain(..)
            .filter_map(|marked| marked.checked_sub(evicted_count))
            .collect();
    }

    /// Drop every entry and end the store's lifetime: the eviction count and
    /// the streaming cursors index rows that no longer exist.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.versions.clear();
        self.memo = MeasureMemo::default();
        self.frame_plan = FramePlan::default();
        self.memo_width = None;
        self.evicted_total = 0;
        self.remeasured_total = 0;
        self.measure_epoch = 0;
        self.stale_entries.clear();
        self.assistant_stream_start = None;
        self.assistant_stream_inference = None;
        self.reasoning_stream_start = None;
        self.reasoning_stream_inference = None;
        self.expanded_rails.clear();
        self.summary_stream_start = None;
        self.diff_gate = None;
    }

    // region:    --- Accessors

    /// Lifetime count of entries dropped by the transcript cap.
    pub(crate) fn evicted_total(&self) -> usize {
        self.evicted_total
    }

    /// Lifetime count of single-entry re-measures. A streamed burst of chunks
    /// leaves one measure per painted frame behind, so the growth of this count
    /// is what the deferred measure saves.
    pub(crate) fn remeasured_total(&self) -> usize {
        self.remeasured_total
    }

    pub(crate) fn truncate(&mut self, len: usize) {
        let dropped: Vec<u64> = (len..self.entries.len())
            .filter_map(|index| self.versions.get(index))
            .map(|version| version.id)
            .collect();
        self.entries.truncate(len);
        self.versions.truncate(len);
        for id in dropped {
            self.expanded_rails.remove(&id);
        }
        self.stale_entries.retain(|&marked| marked < len);
        if self.memo_width.is_some() {
            self.memo.metrics.truncate(len);
            self.memo.head_columns.truncate(len);
            self.rebuild_plan();
        }
    }

    // endregion: --- Accessors
}

// region:    --- Support

/// The diff matcher's answer for the open streamed block, and the measure epoch
/// (painted frame) it was computed in.
///
/// The answer is a memo, not stored state the surface reads: it expires with the
/// frame that computed it, and [`TranscriptStore::key_assistant_stream`] and
/// [`TranscriptStore::close_assistant_stream`] drop it when the block they key
/// is re-keyed or closed. Its whole purpose is to keep a whole-text markdown
/// projection off the per-chunk fold path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiffGate {
    epoch: usize,
    repeats: bool,
}

// endregion: --- Support

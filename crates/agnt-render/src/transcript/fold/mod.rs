//! The record → entry mapping: one `SessionRecord` folds into one entry list.
//!
//! Both surfaces fold the same record vocabulary, so the mapping lives here,
//! once. The fold owns no storage: a record's entries land in the list the
//! surface hands it ([`TranscriptList`]), and the streaming boundaries live in
//! that list because the list is what shifts them when it drops a row. What the
//! fold does own is the identity-keyed state the mapping needs — which entries a
//! later record still changes, the entry each call owns, and the cards that
//! arrived before their call. Nothing here carries a position, a frontier or a
//! width: those are the surface's.

// region:    --- Modules

mod compaction;
mod reasoning;
mod streams;
mod support;
mod tools;

#[cfg(test)]
#[path = "../../../test/transcript/fold/a2a_row.rs"]
mod a2a_row_test;

#[cfg(test)]
#[path = "../../../test/fold.rs"]
mod fold_test;

// endregion: --- Modules

use std::collections::{BTreeSet, HashMap};

use agnt_kernel::{
    A2aTaskRecord, ExternalTaskState, InferenceId, NoticeKind as RecordNotice, PromptStamps,
    SessionLifecycle, SessionRecord, ToolCall, ToolCallId, ToolRecord,
};

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::ir::MessageRole;
use crate::transcript::renderer::ItemStatus;
use support::entry_status;
use tools::Card;

// region:    --- Types

/// One streamed block: where it sits in the entry list, and the call that opened
/// it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamCursor {
    /// The entry the block streams into, while it streams.
    pub start: Option<usize>,
    /// The call the block belongs to.
    pub inference: Option<InferenceId>,
}

/// What one record did to the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FoldReport {
    /// The record wrote something a surface repaints for.
    pub changed: bool,
    /// The record pushed an entry, so a surface that follows its tail may
    /// scroll.
    pub pushed: bool,
}

impl FoldReport {
    pub(super) const NONE: Self = Self {
        changed: false,
        pushed: false,
    };

    pub(super) const CHANGED: Self = Self {
        changed: true,
        pushed: false,
    };

    pub(super) const PUSHED: Self = Self {
        changed: true,
        pushed: true,
    };
}

/// The gate's door: the card a call's own arguments answer.
///
/// The derivation belongs to the crate that owns the gate, so the fold asks the
/// surface for it rather than reaching for it. A surface that cards no call on
/// its own hands [`NoDoor`].
pub trait Door {
    /// The card `call`'s own arguments answer, or `None` when they answer none.
    fn door_card(&self, call: &ToolCall) -> Option<String>;
}

/// A surface that derives no card of its own.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoDoor;

impl Door for NoDoor {
    fn door_card(&self, _call: &ToolCall) -> Option<String> {
        None
    }
}

/// The entry list a record folds into.
///
/// Each surface owns its list — the drawer's items, the pane's entries with
/// their measure cache and cap — so the fold writes through this seam. The
/// streaming boundaries live here too: they are positions in the list, and the
/// list is what shifts them when a cap drops a row from the front.
pub trait TranscriptList {
    /// Claim the next fold ordinal. `false` means this list already holds the
    /// record, so nothing is written. A list with no ordinal claims every
    /// record.
    fn claim(&mut self) -> bool;

    /// How many entries the list holds.
    fn entries_len(&self) -> usize;

    /// The entry at `index`.
    fn entry(&self, index: usize) -> Option<&TranscriptEntry>;

    /// The entry at `index`, for an in-place update.
    fn entry_mut(&mut self, index: usize) -> Option<&mut TranscriptEntry>;

    /// Append one entry and answer the position it landed on.
    ///
    /// A list that drops rows from its front is the list's own business: it
    /// shifts its boundaries itself, and the fold's indices are moved by
    /// [`TranscriptFold::shift`] from the surface that owns the drop.
    fn append(&mut self, entry: TranscriptEntry) -> usize;

    /// Drop every entry from `len` on.
    fn truncate(&mut self, len: usize);

    /// The streamed answer block's boundary.
    fn answer(&self) -> StreamCursor;

    /// Move the streamed answer block's boundary.
    fn set_answer(&mut self, cursor: StreamCursor);

    /// The reasoning rail's boundary.
    fn reasoning(&self) -> StreamCursor;

    /// Move the reasoning rail's boundary.
    fn set_reasoning(&mut self, cursor: StreamCursor);

    /// The streamed compaction summary's first entry, while it streams.
    fn summary_start(&self) -> Option<usize>;

    /// Move the streamed compaction summary's first entry.
    fn set_summary_start(&mut self, start: Option<usize>);
}

/// The record → entry mapping, and the call state a later record still owns.
#[derive(Debug, Clone, Default)]
pub struct TranscriptFold {
    /// The entries a later record still owns, oldest first. A surface that
    /// scrolls its rows instead of repainting them reads this as the frontier
    /// its frame stops being final at: every entry before the first one here is
    /// finished.
    open: BTreeSet<usize>,
    /// Every dispatched call's entry, keyed by the call's own id.
    tools: HashMap<ToolCallId, usize>,
    /// Cards that arrived before their call did. The gate lane and the stream
    /// lane are independent publications, so a card can reach this fold ahead of
    /// the `Started` record it belongs to; it lands when that record folds.
    pending_cards: HashMap<ToolCallId, Card>,
    /// Whether the records folding now are a replayed log — a hydration or a
    /// session switch — rather than this process's live run. A replayed entry
    /// keeps no timing: the bound a call ran under is the live run's reading
    /// alone.
    replay: bool,
}

// endregion: --- Types

// region:    --- Fold

impl TranscriptFold {
    /// Fold one record into `list`.
    ///
    /// The list numbers its own records: a record it already holds folds
    /// nothing, and the fold's cursors move only on a record it takes. `door` is
    /// the surface's reach to the gate; `now_millis` is the instant the surface
    /// folded the record, for the rows no record stamps.
    pub fn apply<L, D>(
        &mut self,
        list: &mut L,
        record: &SessionRecord,
        door: &D,
        now_millis: Option<i64>,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
        D: Door + ?Sized,
    {
        if !list.claim() {
            return FoldReport::NONE;
        }
        if let SessionRecord::Session(lifecycle) = record {
            self.stamp_lifecycle(lifecycle);
        }
        match record {
            SessionRecord::Prompt(prompt) => {
                self.push_message(list, MessageRole::User, &prompt.text, &prompt.stamps)
            }
            // A peer task that reached a terminal state is one user row, drawn
            // by the fold from the record it carries. No record stamps it, so
            // the row carries the instant the surface folded it.
            SessionRecord::A2aTask(task) => {
                let stamps = PromptStamps {
                    millis: now_millis,
                    model: None,
                    agent: None,
                };
                self.push_message(list, MessageRole::User, &a2a_completion_row(task), &stamps)
            }
            SessionRecord::Inference(record) => self.fold_inference(list, record),
            SessionRecord::Tool(ToolRecord::Started { call }) => self.start_tool(list, call, door),
            SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                elapsed_millis,
            }) => self.complete_tool(list, call, outcome, *elapsed_millis),
            SessionRecord::Permission(record) => self.fold_permission(list, record),
            SessionRecord::Compaction(record) => self.fold_compaction(list, record),
            SessionRecord::Notice(record) => match record.kind {
                RecordNotice::System => self.push_notice(list, record.text.clone()),
                RecordNotice::TurnError => self.apply_turn_error(list, &record.text),
                // A warning is footer state, never a transcript row.
                RecordNotice::Warning => FoldReport::NONE,
            },
            // A session or turn boundary is the surface's own bookkeeping, not a
            // row.
            SessionRecord::Session(_) | SessionRecord::Turn(_) => FoldReport::NONE,
        }
    }

    /// Fold one streamed answer delta, whichever lane carried it.
    ///
    /// The surface's narration lane publishes the same delta the record lane
    /// does, so both reach the block through this one path.
    pub fn apply_answer_chunk<L>(
        &mut self,
        list: &mut L,
        inference: InferenceId,
        aggregated: &str,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        self.fold_answer(list, inference, aggregated)
    }

    /// Fold one streamed reasoning delta, whichever lane carried it.
    pub fn apply_reasoning_chunk<L>(
        &mut self,
        list: &mut L,
        inference: InferenceId,
        aggregated: &str,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        self.fold_reasoning(list, inference, aggregated)
    }

    /// Record a turn-level error as its notice row.
    ///
    /// The narration lane and the record lane carry the same error, and the row
    /// it paints reads the same whichever lane a surface folds.
    pub fn apply_turn_error<L>(&mut self, list: &mut L, text: &str) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        self.push_notice(list, format!("{}{text}", support::TURN_ERROR_PREFIX))
    }

    /// Discard the blocks the active call streamed so far.
    ///
    /// A retried call's output was provisional: both lanes are cut back to where
    /// the call opened — the answer block and the reasoning rail — and both
    /// cursors close. Answers whether a lane was open, so the surface repaints
    /// only when something changed.
    pub fn discard_streamed<L>(&mut self, list: &mut L) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        let start = match (list.answer().start, list.reasoning().start) {
            (Some(answer), Some(reasoning)) => Some(answer.min(reasoning)),
            (answer, reasoning) => answer.or(reasoning),
        };
        let Some(start) = start else {
            return false;
        };
        list.truncate(start);
        self.prune_open(start);
        list.set_answer(StreamCursor::default());
        list.set_reasoning(StreamCursor::default());
        true
    }

    /// Close the open lanes: the turn is over, so a rail still streaming is
    /// `Cancelled`, and the next call opens fresh boundaries.
    pub fn close_lanes<L>(&mut self, list: &mut L) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        let stopped = self.close_reasoning(list, ItemStatus::Cancelled);
        let closed = self.close_answer(list);
        list.set_answer(StreamCursor::default());
        stopped || closed
    }

    /// The first entry a later record can still change.
    ///
    /// `None` means the frame is settled: every row it holds is final.
    pub fn frontier(&self) -> Option<usize> {
        self.open.first().copied()
    }

    /// The newest entry still running, when one is: the row a surface keeps live
    /// while the turn runs.
    pub fn running<'a, L>(&self, list: &'a L) -> Option<&'a TranscriptEntry>
    where
        L: TranscriptList + ?Sized,
    {
        (0..list.entries_len())
            .rev()
            .filter_map(|index| list.entry(index))
            .find(|entry| entry_status(entry) == Some(ItemStatus::InProgress))
    }

    /// Whether the open entry at `index` only extends its last row.
    ///
    /// A streamed answer block grows by appending: the rows it has already
    /// closed stay where they are, so a surface may print all but its last. A
    /// tool, rail, or task entry is rewritten whole — its call line says
    /// something else once its content lands — so none of its rows are final.
    pub fn streams_last_row<L>(&self, list: &L, index: usize) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        list.answer().start == Some(index)
    }

    /// Move every index the fold holds down by `evicted`, dropping the ones the
    /// list dropped.
    pub fn shift(&mut self, evicted: usize) {
        if evicted == 0 {
            return;
        }
        self.open = self
            .open
            .iter()
            .filter_map(|index| index.checked_sub(evicted))
            .collect();
        self.tools = self
            .tools
            .iter()
            .filter_map(|(id, index)| index.checked_sub(evicted).map(|index| (id.clone(), index)))
            .collect();
    }

    /// End the fold's lifetime: no entry it held is reachable any more.
    pub fn clear(&mut self) {
        self.open.clear();
        self.tools.clear();
        self.pending_cards.clear();
    }

    /// Mark the records folding now as a replayed log, or as this process's own
    /// live run.
    ///
    /// A surface that replays a stored log for its own reasons says so here; the
    /// record stream's own session boundaries say it too, so a fold that never
    /// calls this still reads a hydrated start as a replay.
    pub fn set_replay(&mut self, replay: bool) {
        self.replay = replay;
    }
}

// endregion: --- Fold

// region:    --- Support

/// Take the liveness a session boundary names: a hydrated start and a session
/// switch replay a stored log, a fresh start is this process's own run.
impl TranscriptFold {
    fn stamp_lifecycle(&mut self, lifecycle: &SessionLifecycle) {
        match lifecycle {
            SessionLifecycle::Started { hydrated, .. } => self.replay = *hydrated,
            SessionLifecycle::Switched { .. } => self.replay = true,
            SessionLifecycle::Ended { .. }
            | SessionLifecycle::AgentSwitched { .. }
            | SessionLifecycle::ModelSwitched { .. } => {}
        }
    }
}

/// The single user row a surface draws for a peer task that reached a terminal
/// state: this drawer's family prefix, the task's short id, the peer's label and
/// the state's word.
fn a2a_completion_row(record: &A2aTaskRecord) -> String {
    format!(
        "[A2A] Task {} by {}: {}.",
        short_id(&record.task.id),
        record.agent_label,
        state_word(record.task.status.state)
    )
}

/// The bytes a row keeps of a task id: a short prefix, like a git SHA's.
const SHORT_ID_BYTES: usize = 8;

/// The first [`SHORT_ID_BYTES`] of an id; a shorter id passes through, and so
/// does one whose eighth byte falls inside a character.
fn short_id(id: &str) -> &str {
    id.get(..SHORT_ID_BYTES).unwrap_or(id)
}

/// The drawer's word for a task state: the wire enum's own name, without its
/// `TASK_STATE_` prefix, so a row reads `REJECTED` and never the wire token.
fn state_word(state: ExternalTaskState) -> &'static str {
    match state {
        ExternalTaskState::Unspecified => "UNSPECIFIED",
        ExternalTaskState::Submitted => "SUBMITTED",
        ExternalTaskState::Working => "WORKING",
        ExternalTaskState::InputRequired => "INPUT_REQUIRED",
        ExternalTaskState::Completed => "COMPLETED",
        ExternalTaskState::Failed => "FAILED",
        ExternalTaskState::Canceled => "CANCELED",
        ExternalTaskState::Rejected => "REJECTED",
        ExternalTaskState::AuthRequired => "AUTH_REQUIRED",
    }
}

// endregion: --- Support

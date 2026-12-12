//! tool-event reducer.

use std::collections::{HashMap, VecDeque};

use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::Display;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::{ToolCall, ToolCallId, ToolOutcome};
use agnt_runtime::session::tool_status::ToolStatus;

use super::transcript_store::TranscriptStore;
use super::{ToolCallLine, ToolCallStatus};

/// Tool-domain state extracted from `AppState`: the tool-call rows tracked by
/// key, the active (in-progress) call ids per key, and the next call id.
///
/// Completion de-duplication is structural: the preview and the completion are
/// written to the same transcript entry by index, so a finished call cannot gain
/// a second block. The `ToolCompleted` event carries no display — the drawer
/// derives the completion body from the call and the handler's own payload.
#[derive(Debug, Clone)]
pub struct ToolState {
    pub(crate) calls: Vec<ToolCallLine>,
    pub(crate) active_ids_by_key: HashMap<String, VecDeque<u64>>,
    next_call_id: u64,
    /// Whether a replay batch is folding. A switch publishes the switched-to
    /// session's whole log; the calls it carries have no gate record, so each
    /// derives its card from the call itself. The first live turn after the
    /// batch ends that, and the gate returns to being the only live card source.
    replay_open: bool,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            calls: Vec::new(),
            active_ids_by_key: HashMap::new(),
            next_call_id: 1,
            replay_open: false,
        }
    }
}

impl ToolState {
    /// Fold a `ToolStarted` event: push the tool block and record its tracked
    /// call. Returns whether the TUI changed.
    pub fn start_call(&mut self, store: &mut TranscriptStore, call: &ToolCall) -> bool {
        self.start_tool_call(store, call);
        true
    }

    /// Fold a `ToolCompleted` event: close the tracked call and record the
    /// outcome display on the entry's result slot in place. A completion that
    /// carries no display records nothing — the entry keeps its preview, if
    /// any, and the store gains no entry.
    pub fn complete_call(
        &mut self,
        store: &mut TranscriptStore,
        call: &ToolCall,
        outcome: &ToolOutcome,
        elapsed_millis: Option<u64>,
    ) -> bool {
        let block_index = self.finish_tool_call(store, call.id(), Some(outcome.status()));

        // The drawer derives the completion body from the call and its result
        // data; nothing about the display travels on the event.
        if let Some(display) = call.result_body(Some(outcome.text()), outcome.status())
            && let Some(block_index) = block_index
        {
            store.set_tool_result_at(block_index, display);
        }
        // The producer's measure lands on the entry it measured, so the settled
        // rail prints the call's own time rather than its bound.
        if let Some(elapsed_millis) = elapsed_millis
            && let Some(block_index) = block_index
        {
            store.set_tool_elapsed_at(block_index, elapsed_millis);
        }

        true
    }

    /// Open a replay batch: the switch marker has folded, and the replayed log's
    /// own turn boundaries end the turns it carries at rest.
    pub(crate) fn open_replay(&mut self) {
        self.replay_open = true;
    }

    /// Close the replay batch: the first live turn after it is a live turn.
    pub(crate) fn close_replay(&mut self) {
        self.replay_open = false;
    }

    /// Whether a replay batch is folding: a switch published the switched-to
    /// session's log and the first live turn has not started yet.
    pub(crate) fn replay_open(&self) -> bool {
        self.replay_open
    }

    pub(crate) fn start_tool_call(&mut self, store: &mut TranscriptStore, call: &ToolCall) {
        let status = ItemStatus::InProgress;
        let entry = ToolEntry {
            call: call.clone(),
            preview: None,
            result: None,
            status,
            elapsed_millis: None,
        };
        let evicted = store.push_entry(TranscriptEntry::Tool(entry));
        // Pre-compensate for this push's evictions: the store shifts the
        // streaming cursors itself, and `reduce` shifts the domain bookkeeping
        // by the same count when the event returns. Storing the fresh entry in
        // pre-shift coordinates makes both shifts agree.
        let block_index = store.len().saturating_sub(1) + evicted;

        super::tool_calls::ToolCallBookkeeping::new(
            &mut self.calls,
            &mut self.active_ids_by_key,
            &mut self.next_call_id,
        )
        .start_tool_call(call.id(), block_index);
    }

    /// Attach a pre-execution preview (edit diff, nu code) to the pending tool
    /// entry in place. The entry keeps its identity, so no companion entry is
    /// pushed and the call line never becomes a separate visual unit.
    ///
    /// The preview's lines come from [`Display::project_lines`] at render
    /// time — the same projection the tool block's preview path uses — so the
    /// two cannot drift apart. Returns whether a preview was set.
    pub(crate) fn set_tool_preview(
        &mut self,
        store: &mut TranscriptStore,
        id: &ToolCallId,
        preview: &Display,
    ) -> bool {
        let block_index = self
            .calls
            .iter()
            .rev()
            .find(|tool| tool.key() == id)
            .and_then(|tool| tool.block_index);
        let Some(block_index) = block_index else {
            return false;
        };

        store.set_tool_preview_at(block_index, preview.clone())
    }

    /// Attach the pre-run card the gate record owes the pending call `call`
    /// names. The drawer needs the call itself and the producer's content,
    /// never a pre-rendered payload: the card is derived from the call, exactly
    /// as the live path derives it.
    ///
    /// Returns whether a card was set. A call with no card, and a call the
    /// surface is not tracking, both leave it unchanged.
    pub(crate) fn set_preview(
        &mut self,
        store: &mut TranscriptStore,
        call: &ToolCall,
        shows_preview: bool,
        preview: Option<&str>,
    ) -> bool {
        // The producer supplies content only when it computed one, and the flag
        // says whether a card exists at all.
        if !shows_preview || self.open_call_index(call.id()).is_none() {
            return false;
        }
        let Some(display) = call.preview_body(preview) else {
            return false;
        };
        self.set_tool_preview(store, call.id(), &display)
    }

    /// Attach the card a refresh re-rendered for a call the surface has settled.
    ///
    /// A settled call keeps the row it was drawn on and the preview field that row
    /// holds: the result data is frozen, the view a wider terminal or a new palette
    /// decides is not. The fold goes through the same block-index seam the pending
    /// path uses, so the row keeps its identity and no entry is pushed. Returns
    /// whether a card was set; a content the drawer derives no card from leaves the
    /// last card in place.
    pub(crate) fn set_settled_preview(
        &mut self,
        store: &mut TranscriptStore,
        call: &ToolCall,
        preview: Option<&str>,
    ) -> bool {
        let Some(display) = call.preview_body(preview) else {
            return false;
        };
        self.set_tool_preview(store, call.id(), &display)
    }

    /// The calls the surface tracks, open and settled, each with the name and
    /// arguments its own entry holds.
    ///
    /// A card follows the terminal it is drawn into for the call's whole life, so a
    /// refresh names a settled call exactly as an open one: the entry keeps the
    /// arguments the card is derived from after the call finishes.
    pub(crate) fn tracked_calls(&self, store: &TranscriptStore) -> Vec<ToolCall> {
        self.tracked_rows(store)
            .map(|(_, call)| call.clone())
            .collect()
    }

    /// The calls the surface still has open, each with the name and arguments its
    /// card is derived from.
    ///
    /// A card a pending call holds is the gate's, and an answer lands on it through
    /// the gate's own path; a settled call is named by [`Self::tracked_calls`] and
    /// folds through [`Self::set_settled_preview`].
    pub(crate) fn open_calls(&self, store: &TranscriptStore) -> Vec<ToolCall> {
        self.tracked_rows(store)
            .filter(|(line, _)| line.status == ToolCallStatus::InProgress)
            .map(|(_, call)| call.clone())
            .collect()
    }

    /// The tracked rows whose entry the transcript still holds, each with the call
    /// that entry carries. An evicted entry takes its row with it.
    fn tracked_rows<'a>(
        &'a self,
        store: &'a TranscriptStore,
    ) -> impl Iterator<Item = (&'a ToolCallLine, &'a ToolCall)> + 'a {
        self.calls.iter().filter_map(move |line| {
            let index = line.block_index?;
            match store.entries.get(index)? {
                TranscriptEntry::Tool(entry) => Some((line, &entry.call)),
                _ => None,
            }
        })
    }

    /// The call the transcript tracks under `key`, when one is open.
    ///
    /// A record that names a call by id alone still owes it a card; the call's
    /// own arguments, which the card is derived from, are the tracked entry's.
    pub(crate) fn tracked_call(
        &self,
        store: &TranscriptStore,
        key: &ToolCallId,
    ) -> Option<ToolCall> {
        let block_index = self.open_call_index(key)?;
        match store.entries.get(block_index)? {
            TranscriptEntry::Tool(entry) => Some(entry.call.clone()),
            _ => None,
        }
    }

    /// The transcript entry an open call occupies: the row a card set through the
    /// gate's own path lands on.
    ///
    /// The filter is the pending fold target, never a claim about cards: a card
    /// follows the terminal for the call's whole life, so a settled call keeps its
    /// row and folds a re-rendered preview through the block-index seam
    /// ([`Self::set_settled_preview`], [`Self::set_tool_preview`]).
    fn open_call_index(&self, key: &ToolCallId) -> Option<usize> {
        self.calls
            .iter()
            .rev()
            .find(|call| call.status == ToolCallStatus::InProgress && call.key() == key)
            .and_then(|call| call.block_index)
    }

    /// Close the tracked call and stamp the entry's terminal status. Returns
    /// the entry index of the finished call, so the caller can record its
    /// completion display in place.
    ///
    /// The status is the variant the completion carries; `None` is a call
    /// nothing finished. The bookkeeping's success verdict is the status's own:
    /// only a success is one.
    pub(crate) fn finish_tool_call(
        &mut self,
        store: &mut TranscriptStore,
        id: &ToolCallId,
        status: Option<ToolStatus>,
    ) -> Option<usize> {
        let item_status = match status {
            Some(ToolStatus::Success) => ItemStatus::Done,
            Some(ToolStatus::Failed) => ItemStatus::Failed,
            Some(ToolStatus::Cancelled) => ItemStatus::Cancelled,
            None => ItemStatus::Unknown,
        };
        let success = status.map(|status| matches!(status, ToolStatus::Success));
        let index = super::tool_calls::ToolCallBookkeeping::new(
            &mut self.calls,
            &mut self.active_ids_by_key,
            &mut self.next_call_id,
        )
        .finish_tool_call(id, success, store.entries_mut(), item_status);
        // The bookkeeping stamps the entry's status through the entry slice, so
        // the store has to be told: the rows parked for the old glyph describe
        // content that is no longer on screen.
        if let Some(index) = index {
            store.bump_revision(index);
        }
        index
    }
}

//! The tool card: one entry per call for its whole life.
//!
//! The drawer derives the card and the completion body from the call and the
//! producer's content; nothing rendered travels on a record. The gate lane and
//! the stream lane publish independently, so a card that arrives before its
//! call's `Started` record waits for it and lands when that record folds.

use agnt_kernel::{AutoResolution, PermissionRecord, ToolCall, ToolCallId, ToolOutcome};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::renderer::ItemStatus;

use super::{Card, TranscriptFold};
use crate::renderer::backend::tool_status;

// region:    --- Tools

impl TranscriptFold {
    /// Push the entry a dispatched call owns, and land the card a gate beat that
    /// arrived ahead of it already computed.
    pub(super) fn start_tool(&mut self, call: &ToolCall) {
        let index = self.push(TranscriptEntry::Tool(ToolEntry {
            call: call.clone(),
            preview: None,
            result: None,
            status: ItemStatus::InProgress,
            elapsed_millis: None,
        }));
        self.tools.insert(call.id().clone(), index);
        if let Some(card) = self.pending_cards.remove(call.id()) {
            self.attach_card(call, card.content.as_deref());
        }
    }

    /// Settle the call's entry in place: the disposition, the completion body,
    /// and the producer's measure.
    pub(super) fn complete_tool(
        &mut self,
        call: &ToolCall,
        outcome: &ToolOutcome,
        elapsed_millis: Option<u64>,
    ) {
        let Some(index) = self.tools.get(call.id()).copied() else {
            return;
        };
        // The drawer derives the completion body from the call and its result
        // data; nothing about the display travels on the record.
        let result = call.result_body(Some(outcome.text()), outcome.status());
        let status = tool_status(outcome.status());
        let Some(TranscriptEntry::Tool(entry)) = self.entries.get_mut(index) else {
            return;
        };
        entry.status = status;
        if let Some(display) = result {
            entry.result = Some(display);
        }
        if let Some(elapsed_millis) = elapsed_millis {
            entry.elapsed_millis = Some(elapsed_millis);
        }
    }

    pub(super) fn fold_permission(&mut self, record: &PermissionRecord) {
        match record {
            PermissionRecord::Requested {
                call,
                shows_preview,
                preview,
                ..
            } => self.card(call, *shows_preview, preview.as_deref()),
            // A policy decided before any card was opened, so this record is the
            // only carrier of the card's trigger. The call itself is the entry's.
            PermissionRecord::AutoResolved {
                action,
                call_id,
                shows_preview,
                preview,
                ..
            } => {
                if *action != AutoResolution::Allow {
                    return;
                }
                let Some(call) = call_id.as_ref().and_then(|id| self.call_of(id)) else {
                    return;
                };
                self.card(&call, *shows_preview, preview.as_deref());
            }
            // The gate's echo records carry no view of their own.
            PermissionRecord::Decided { .. }
            | PermissionRecord::TimedOut { .. }
            | PermissionRecord::Ignored { .. }
            | PermissionRecord::Cancelled { .. } => {}
        }
    }

    /// Attach the card `content` forms on the call's own entry.
    fn card(&mut self, call: &ToolCall, shows_preview: bool, content: Option<&str>) {
        if !shows_preview {
            return;
        }
        if !self.tools.contains_key(call.id()) {
            self.pending_cards.insert(
                call.id().clone(),
                Card {
                    content: content.map(str::to_string),
                },
            );
            return;
        }
        self.attach_card(call, content);
    }

    fn attach_card(&mut self, call: &ToolCall, content: Option<&str>) {
        let Some(index) = self.tools.get(call.id()).copied() else {
            return;
        };
        let Some(display) = call.preview_body(content) else {
            return;
        };
        if let Some(TranscriptEntry::Tool(entry)) = self.entries.get_mut(index) {
            entry.preview = Some(display);
        }
    }

    /// The call whose entry the id names.
    fn call_of(&self, id: &ToolCallId) -> Option<ToolCall> {
        let index = self.tools.get(id).copied()?;
        match self.entries.get(index)? {
            TranscriptEntry::Tool(entry) => Some(entry.call.clone()),
            _ => None,
        }
    }
}

// endregion: --- Tools

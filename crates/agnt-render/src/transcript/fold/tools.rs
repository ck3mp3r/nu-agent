//! The tool card: one entry per call for its whole life.
//!
//! The fold derives the card and the completion body from the call and the
//! producer's content; nothing rendered travels on a record. The gate lane and
//! the stream lane publish independently, so a card that arrives before its
//! call's `Started` record waits for it and lands when that record folds.

use agnt_kernel::{AutoResolution, PermissionRecord, ToolCall, ToolCallId, ToolOutcome};

use super::{Door, FoldReport, TranscriptFold, TranscriptList};
use crate::tool_view::ToolView;
use crate::transcript::entry::{ToolEntry, TranscriptEntry};
use crate::transcript::renderer::ItemStatus;

// region:    --- Types

/// A card the gate owed a call: the content only the producer can supply.
#[derive(Debug, Clone)]
pub(super) struct Card {
    content: Option<String>,
}

// endregion: --- Types

// region:    --- Tools

impl TranscriptFold {
    /// Push the entry a dispatched call owns, and land the card a gate beat that
    /// arrived ahead of it already computed.
    ///
    /// The gate beat is the producer's answer and outranks anything the door
    /// derives; a call no beat carded yet takes the card its own arguments answer
    /// through the door the surface reaches.
    pub(super) fn start_tool<L, D>(&mut self, list: &mut L, call: &ToolCall, door: &D) -> FoldReport
    where
        L: TranscriptList + ?Sized,
        D: Door + ?Sized,
    {
        let index = self.push_open(
            list,
            TranscriptEntry::Tool(ToolEntry {
                call: call.clone(),
                preview: None,
                result: None,
                status: ItemStatus::InProgress,
                elapsed_millis: None,
            }),
        );
        self.tools.insert(call.id().clone(), index);
        // A card that arrived before its call is the gate's: it lands even when it
        // carries no content, because the absence is the producer's answer too.
        if let Some(card) = self.pending_cards.remove(call.id()) {
            self.attach_card(list, call, card.content.as_deref());
            return FoldReport::PUSHED;
        }
        let content = door.door_card(call);
        self.attach_card(list, call, content.as_deref());
        FoldReport::PUSHED
    }

    /// Settle the call's entry in place: the disposition, the completion body,
    /// and the producer's measure.
    pub(super) fn complete_tool<L>(
        &mut self,
        list: &mut L,
        call: &ToolCall,
        outcome: &ToolOutcome,
        elapsed_millis: Option<u64>,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        let Some(index) = self.tools.get(call.id()).copied() else {
            return FoldReport::NONE;
        };
        // The drawer derives the completion body from the call and its result
        // data; nothing about the display travels on the record.
        let result = call.result_body(Some(outcome.text()), outcome.status());
        let status = ItemStatus::of_tool(outcome.status());
        let Some(TranscriptEntry::Tool(entry)) = list.entry_mut(index) else {
            return FoldReport::NONE;
        };
        entry.status = status;
        if let Some(display) = result {
            entry.result = Some(display);
        }
        if let Some(elapsed_millis) = elapsed_millis {
            entry.elapsed_millis = Some(elapsed_millis);
        }
        // The call has settled: nothing a later record carries changes its row.
        self.close(index);
        FoldReport::CHANGED
    }

    pub(super) fn fold_permission<L>(
        &mut self,
        list: &mut L,
        record: &PermissionRecord,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        match record {
            PermissionRecord::Requested {
                call,
                shows_preview,
                preview,
                ..
            } => self.card(list, call, *shows_preview, preview.as_deref()),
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
                    return FoldReport::NONE;
                }
                let Some(call) = call_id.as_ref().and_then(|id| self.call_of(list, id)) else {
                    return FoldReport::NONE;
                };
                self.card(list, &call, *shows_preview, preview.as_deref())
            }
            // The gate's echo records carry no view of their own.
            PermissionRecord::Decided { .. }
            | PermissionRecord::TimedOut { .. }
            | PermissionRecord::Ignored { .. }
            | PermissionRecord::Cancelled { .. } => FoldReport::NONE,
        }
    }

    /// Land the card a gate beat names on the call's own entry.
    ///
    /// The beat is the producer's answer and outranks the door, in both
    /// directions: a beat that carries content is the card, and a beat that
    /// answers none clears the card the door had filled. A beat that arrives
    /// before its call is held until that call starts.
    fn card<L>(
        &mut self,
        list: &mut L,
        call: &ToolCall,
        shows_preview: bool,
        content: Option<&str>,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        let content = if shows_preview { content } else { None };
        if !self.tools.contains_key(call.id()) {
            if shows_preview {
                self.pending_cards.insert(
                    call.id().clone(),
                    Card {
                        content: content.map(str::to_string),
                    },
                );
            }
            return FoldReport::NONE;
        }
        FoldReport {
            changed: self.attach_card(list, call, content),
            pushed: false,
        }
    }

    /// Write the card `content` forms onto the call's own entry, or none when it
    /// forms no card. Answers whether the entry's card moved.
    fn attach_card<L>(&mut self, list: &mut L, call: &ToolCall, content: Option<&str>) -> bool
    where
        L: TranscriptList + ?Sized,
    {
        let Some(index) = self.tools.get(call.id()).copied() else {
            return false;
        };
        let display = call.preview_body(content);
        let unchanged = matches!(
            list.entry(index),
            Some(TranscriptEntry::Tool(entry)) if entry.preview == display
        );
        if unchanged {
            return false;
        }
        if let Some(TranscriptEntry::Tool(entry)) = list.entry_mut(index) {
            entry.preview = display;
            return true;
        }
        false
    }

    /// The call whose open entry the id names.
    ///
    /// A settled call has no row a gate beat can paint: the card it shows is the
    /// one its own completion left, and a re-rendered one is the surface's to
    /// fold.
    fn call_of<L>(&self, list: &L, id: &ToolCallId) -> Option<ToolCall>
    where
        L: TranscriptList + ?Sized,
    {
        let index = self.tools.get(id).copied()?;
        match list.entry(index)? {
            TranscriptEntry::Tool(entry) if entry.status == ItemStatus::InProgress => {
                Some(entry.call.clone())
            }
            _ => None,
        }
    }
}

// endregion: --- Tools

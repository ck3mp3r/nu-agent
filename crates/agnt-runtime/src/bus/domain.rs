//! Level 3 domain methods: the one publication point for each concern they
//! own.
//!
//! A gate record is minted and published in exactly one place, so the facts
//! snapshot a surface draws and the stream record every other consumer folds
//! are the same value.

use std::future::Future;

use agnt_kernel::bus::{
    CancelEvent, CancelTx, ChannelResult, DispositionsTx, FactRecord, FactsTx, PermissionGate,
};
use agnt_kernel::{PermissionRecord, RequestId};

use crate::protocol::event::PermissionRequestContext;

// region:    --- Types

/// The card a call has, as producer-side data.
///
/// `shows_preview` says whether the call has a card at all; `content` is the
/// one datum only the producer can compute (an edit's proposed diff). A card
/// whose content the drawer derives from the call alone carries `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermissionCard {
    pub shows_preview: bool,
    pub content: Option<String>,
}

// endregion: --- Types

// region:    --- Domain Methods

/// Gate publication on the pair of lanes a gate owns: the dispositions record
/// every consumer folds and the facts snapshot a surface draws.
///
/// A gate record is minted and published in exactly one place, so the facts
/// snapshot a surface draws and the stream record every other consumer folds
/// are the same value.
pub(crate) trait PermissionGates {
    /// Open the permission gate for `context` and publish it.
    ///
    /// Mints the request id, publishes the gate snapshot the surface draws and
    /// the `PermissionRecord::Requested` every consumer folds — one value, two
    /// concerns — and hands the id and that same record back to the caller: the
    /// one that awaits the answer is also the one that carries the narration
    /// past the turn.
    fn request_permission(
        &self,
        context: PermissionRequestContext,
        card: PermissionCard,
    ) -> ChannelResult<(RequestId, PermissionRecord)>;

    /// Record one resolution of the open gate and close the gate.
    ///
    /// The resolution rides the dispositions lane for every consumer that folds
    /// gate beats; the snapshot returns to `Idle`, because no card is open any
    /// more.
    fn settle_permission(&self, record: PermissionRecord);

    /// Publish a policy resolution that opened no card.
    ///
    /// Hands the record it published back to the caller, so the caller that
    /// narrates the resolution also carries it to the turn's settle.
    fn auto_resolve_permission(&self, record: PermissionRecord) -> PermissionRecord;
}

impl PermissionGates for (&DispositionsTx, &FactsTx) {
    fn request_permission(
        &self,
        context: PermissionRequestContext,
        card: PermissionCard,
    ) -> ChannelResult<(RequestId, PermissionRecord)> {
        let (dispositions, facts) = *self;
        let request_id = RequestId::mint();
        let record = PermissionRecord::Requested {
            request_id: request_id.clone(),
            call: context.call,
            rule_identity: context.matched_rule_identity,
            scope: context.scope,
            pattern: context.pattern,
            target_field: context.target_field,
            mode: context.mode,
            summary: context.summary,
            shows_preview: card.shows_preview,
            preview: card.content,
        };
        let _ = facts.publish(FactRecord::PermissionGate(PermissionGate::Prompting(
            Box::new(record.clone()),
        )));
        let _ = dispositions.publish(record.clone());
        Ok((request_id, record))
    }

    fn settle_permission(&self, record: PermissionRecord) {
        let (dispositions, facts) = *self;
        let _ = dispositions.publish(record);
        let _ = facts.publish(FactRecord::PermissionGate(PermissionGate::Idle));
    }

    fn auto_resolve_permission(&self, record: PermissionRecord) -> PermissionRecord {
        let (dispositions, facts) = *self;
        let _ = facts.publish(FactRecord::PermissionGate(PermissionGate::AutoResolved(
            Box::new(record.clone()),
        )));
        let _ = dispositions.publish(record.clone());
        record
    }
}

/// Cancellation publication on the cancel channel.
pub trait RequestCancel {
    /// Publish a `CancelEvent::Requested`.
    fn request_cancel(&self) -> impl Future<Output = ChannelResult<()>> + Send;
}

impl RequestCancel for CancelTx {
    async fn request_cancel(&self) -> ChannelResult<()> {
        self.send(CancelEvent::Requested).await
    }
}

// endregion: --- Domain Methods

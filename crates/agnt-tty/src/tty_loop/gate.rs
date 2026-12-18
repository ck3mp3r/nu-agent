//! The permission gate: the ask the loop draws and the decision it returns.
//!
//! The gate is a selector whose rows are fixed decisions. The runtime's ask
//! arrives as a `PermissionRecord::Requested` — the kernel's own ask data, so the
//! loop answers what the producer computed — and the loop's answer leaves as
//! `PermissionRecord::Decided`, the one decision shape the bus publishes. The
//! ask and the answer both travel over the caller's channels: publishing them,
//! and closing the bus gate with the answer, is the mode's business.

use agnt_kernel::{PermissionDecision, PermissionRecord, RequestId};

// region:    --- Types

/// The open gate: the ask the loop answers, and the record that ends it.
///
/// The gate holds no display of its own: the card is the decision keys and the
/// input frame's rows, while the ask's data — the call's row and the producer's
/// preview band — is the transcript's, folded from the same record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GateModel {
    request_id: RequestId,
    rule_identity: String,
}

// endregion: --- Types

// region:    --- Constructors

impl GateModel {
    /// The gate an ask opens, or `None` for a record that asks nothing.
    pub(crate) fn from_record(record: &PermissionRecord) -> Option<Self> {
        let PermissionRecord::Requested {
            request_id,
            rule_identity,
            ..
        } = record
        else {
            return None;
        };
        Some(Self {
            request_id: request_id.clone(),
            rule_identity: rule_identity.clone(),
        })
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl GateModel {
    /// The decision the user chose, as the record the bus settles with.
    pub(crate) fn decided(&self, decision: PermissionDecision) -> PermissionRecord {
        PermissionRecord::Decided {
            request_id: self.request_id.clone(),
            decision,
            rule_identity: self.rule_identity.clone(),
        }
    }

    /// Whether `record` ends this gate.
    ///
    /// The record that ends an ask names the request it ended, and only that
    /// request's card collapses: an ask that opened after the record was
    /// published stays on screen, and a press on it still answers it.
    pub(crate) fn is_ended_by(&self, record: &PermissionRecord) -> bool {
        match record {
            PermissionRecord::Requested { .. } | PermissionRecord::AutoResolved { .. } => false,
            PermissionRecord::Decided { request_id, .. }
            | PermissionRecord::TimedOut { request_id }
            | PermissionRecord::Ignored { request_id, .. }
            | PermissionRecord::Cancelled { request_id, .. } => *request_id == self.request_id,
        }
    }
}

// endregion: --- Methods

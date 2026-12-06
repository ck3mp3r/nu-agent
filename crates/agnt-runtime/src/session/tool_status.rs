//! The structural tool-call status.
//!
//! A call's status is a variant, never a reading of its result text. The turn
//! settles it when the outcome arrives, the store writes it verbatim, and the
//! resolver matches it. Three variants cover what an outcome can be: a success,
//! a failure, and a call that produced no result (a gate denial, a turn cancel,
//! a wall clock). What differs between non-produced results is content, and
//! content is not a status.

// region:    --- Modules

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::types::{CallId, RigToolErrorKind, ToolExecutionResult};
use agnt_kernel::{ErrorRecord, ToolErrorKind, ToolOutcome};

// endregion: --- Modules

// region:    --- Types

/// The status of one tool call — re-exported from the kernel's record
/// vocabulary: the persisted representation and the narrated one are the same
/// three dispositions, never a re-derived copy.
pub use agnt_kernel::records::ToolStatus;

/// One call's status, as the store carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolStatusRecord {
    /// The call the status belongs to.
    pub call: CallId,
    /// The status itself.
    pub status: ToolStatus,
}

/// Every status a session recorded, by call id as the wire carries it.
///
/// Keyed by the wire form rather than by [`CallId`]: the database stores the id
/// as text, and a rig-issued (local) id reads back without the variant it was
/// made under.
pub type ToolStatusMap = HashMap<String, ToolStatus>;

/// Every failure classification a session recorded, by call id as the wire
/// carries it: the same shape as [`ToolStatusMap`], keyed the same way.
pub(crate) type ToolErrorKindMap = HashMap<String, ToolErrorKind>;

// endregion: --- Types

// region:    --- Functions

/// The status `result` settles with.
///
/// The structured disposition decides, never the result text: a success, a skip
/// the dispatch policy stopped (the permission gate's denial), rig's `cancelled`
/// kind (the turn's cancel or a wall clock stopped the call), and everything
/// else a failure.
pub fn status_of_result(result: &ToolExecutionResult) -> ToolStatus {
    if result.is_success() {
        return ToolStatus::Success;
    }
    if result.is_skipped() {
        return ToolStatus::Cancelled;
    }
    match result.error().map(|error| error.kind()) {
        Some(RigToolErrorKind::Cancelled) => ToolStatus::Cancelled,
        _ => ToolStatus::Failed,
    }
}

/// The record's classification for a rig tool-error kind.
///
/// One variant per stable name, because those names are exactly what a surface
/// prints: nothing is re-classified on the way in, so the rendered label cannot
/// drift between the live row and the record. A function rather than a `From`
/// impl — neither type belongs to this crate, and the kernel cannot name rig.
pub fn error_kind_of(kind: RigToolErrorKind) -> agnt_kernel::ToolErrorKind {
    use agnt_kernel::ToolErrorKind as Record;
    match kind {
        RigToolErrorKind::InvalidArgs => Record::InvalidArgs,
        RigToolErrorKind::Timeout => Record::Timeout,
        RigToolErrorKind::Cancelled => Record::Cancelled,
        RigToolErrorKind::NotFound => Record::NotFound,
        RigToolErrorKind::PermissionDenied => Record::PermissionDenied,
        RigToolErrorKind::RateLimited => Record::RateLimited,
        RigToolErrorKind::Provider => Record::Provider,
        RigToolErrorKind::Network => Record::Network,
        RigToolErrorKind::Other => Record::Other,
    }
}

// endregion: --- Functions

// region:    --- Outcome

/// The outcome one settled tool result publishes.
///
/// The variant is the structured disposition, mapped by [`status_of_result`], so
/// the published record and the persisted status cannot disagree. The failure
/// record is the result's own structured error; a result that carries none (a
/// refusal, a policy skip) classifies as the fallback for its disposition.
///
/// The producer's sentence attaches to a failure only. A call that produced no
/// result keeps the reason the model saw in `text` and states the classification
/// alone — or the not-run constant, which the not-run emitter writes itself.
pub(crate) fn settled_outcome(result: &ToolExecutionResult, text: String) -> ToolOutcome {
    let status = status_of_result(result);
    let error = result.error();
    let sentence = match status {
        ToolStatus::Failed => error.map(|error| error.message().to_string()),
        ToolStatus::Success | ToolStatus::Cancelled => None,
    };
    recorded_outcome(
        status,
        text,
        error.map(|error| error_kind_of(error.kind())),
        sentence,
    )
}

/// The outcome a status and its failure facts describe.
///
/// One mapping for both ways an outcome is built — the live settle and the
/// replay of a stored row — so a replayed completion carries the same shape as
/// the live one. A record with no failure facts keeps today's defaults: a
/// success carries no failure record, and a non-success classifies as the
/// fallback for its disposition.
pub(crate) fn recorded_outcome(
    status: ToolStatus,
    text: String,
    error_kind: Option<ToolErrorKind>,
    error_message: Option<String>,
) -> ToolOutcome {
    let message = error_message.unwrap_or_default();
    match status {
        ToolStatus::Success => ToolOutcome::Success { text },
        ToolStatus::Failed => ToolOutcome::Failed {
            text,
            error: error_record(error_kind, message, ToolErrorKind::Other),
        },
        ToolStatus::Cancelled => ToolOutcome::Cancelled {
            text,
            error: error_record(error_kind, message, ToolErrorKind::Cancelled),
        },
    }
}

// endregion: --- Outcome

// region:    --- Support

/// The failure record the settled result states, classified as `fallback` when
/// the result stated no kind of its own.
fn error_record(
    kind: Option<ToolErrorKind>,
    message: String,
    fallback: ToolErrorKind,
) -> ErrorRecord {
    ErrorRecord {
        kind: kind.unwrap_or(fallback),
        message,
        details: None,
    }
}

// endregion: --- Support

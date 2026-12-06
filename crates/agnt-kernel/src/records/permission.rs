//! The permission vocabulary: the gate's narration, as data.

use super::{AutoResolution, PermissionDecision, RequestId, ToolCall, ToolCallId};

// region:    --- Types

/// The authorization pipeline. A prompted call narrates `Requested` and then
/// exactly one resolution (`Decided`, `TimedOut`, `Ignored`, or `Cancelled`); a
/// call a policy resolved without prompting narrates `AutoResolved` and no
/// `Requested`. These records publish on the dispositions lane, the never-dropped
/// publication: losing one would strand a pause point. The session stream carries
/// them only as the history a resumed or switched session replays.
///
/// Serde is present because the settle persists the card-bearing narration: the
/// stored text is the record's facts with the rendered `preview` stripped (see
/// [`PermissionRecord::stored_form`]), and a reload types it again.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PermissionRecord {
    /// A permission card was opened for the call this record carries.
    ///
    /// The call is the record's identity and the only source of the tool's
    /// name, its arguments and its source: no rendered label rides here, so
    /// every drawer derives the text it prints from the one value the gate saw.
    Requested {
        request_id: RequestId,
        call: ToolCall,
        /// The rule that matched, as data.
        rule_identity: String,
        scope: String,
        pattern: String,
        target_field: Option<String>,
        mode: Option<String>,
        /// The question the card asks, as content text.
        summary: String,
        /// Whether this call has a card at all. The drawer keys its
        /// `preview_body` attempt on this flag and never fabricates one from
        /// it: `true` with `preview: None` draws an empty content slot, which
        /// is exactly what a producer that computed no content shows.
        shows_preview: bool,
        /// The content only the producer can supply — an edit's proposed diff,
        /// planned against the file on disk. A card whose content the drawer
        /// derives from the call alone (a `nu` command) carries `None`.
        preview: Option<String>,
    },
    /// A decision was submitted for the request.
    Decided {
        request_id: RequestId,
        decision: PermissionDecision,
        rule_identity: String,
    },
    /// The request expired without a decision (`ask` means deny on timeout).
    TimedOut { request_id: RequestId },
    /// A submitted decision was discarded.
    Ignored {
        request_id: RequestId,
        reason: String,
    },
    /// The request was abandoned because the turn was cancelled.
    Cancelled {
        request_id: RequestId,
        rule_identity: String,
    },
    /// The policy resolved the call without prompting.
    AutoResolved {
        rule_identity: String,
        action: AutoResolution,
        reason: Option<String>,
        /// The call the policy resolved, so a drawer joins the card to it.
        /// `None` only for a producer that resolved no specific call.
        call_id: Option<ToolCallId>,
        /// Whether this call has a card at all; see
        /// [`PermissionRecord::Requested::shows_preview`].
        shows_preview: bool,
        /// The content only the producer can supply — the would-be diff of an
        /// edit the policy denied. The drawer derives the rest.
        preview: Option<String>,
    },
}

// endregion: --- Types

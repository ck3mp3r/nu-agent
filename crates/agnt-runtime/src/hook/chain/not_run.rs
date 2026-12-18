//! The live sequence for a tool call that never ran.
//!
//! The dispatch gate publishes a call's `ToolStarted` before any of its arms
//! runs. A cancel and a guard that stops the run both end the call before it
//! executes, and neither produces an outcome — so each publishes the same
//! completion, and the live transcript renders the call and the reason it was
//! not run. A permission denial is not this family: it is a skip, which rig
//! settles itself.

use agnt_kernel::bus::Stream;
use agnt_kernel::{
    ErrorRecord, SessionRecord, ToolCall as StreamToolCall, ToolErrorKind as StreamToolErrorKind,
    ToolOutcome as StreamToolOutcome, ToolRecord,
};

/// The completion message for a call the turn stopped before it ran.
///
/// The call never executes, so there is no result to report — the message says
/// why the block is empty.
pub const CANCELLED_DISPATCH_MESSAGE: &str = "Interrupted: the turn stopped before this call ran";

/// The reason a user cancel carries.
///
/// One text, one place: the stop record, rig's stop reason, and the executor's
/// notice all name the same thing.
pub const CANCELLED_STOP_REASON: &str = "Cancelled by user";

/// Why a call never ran.
///
/// The kind is the event-level discriminator: a renderer classifies the
/// sequence as "did not run" without text-matching the message.
pub enum NotRunOutcome {
    /// The turn stopped before the call ran.
    Cancelled,
}

/// How the not-run emitter publishes `ToolStarted`.
pub enum NotRunStart {
    /// Publish `ToolStarted` for this call.
    Publish,
    /// The caller already published `ToolStarted`. The dispatch gate publishes
    /// it before any of its arms runs, so every arm that completes the call
    /// itself marks that completion this way.
    AlreadyPublished,
}

/// The call a not-run emission publishes.
pub struct NotRunCall<'a> {
    /// The tool's name.
    pub tool_name: &'a str,
    /// The tool's source.
    pub source: crate::tools::handler::ToolSource,
    /// The raw JSON arguments.
    pub arguments: &'a str,
    /// How `ToolStarted` reaches the bus.
    pub start: NotRunStart,
    /// How long the call took, as the caller's clock measured it. `None` for a
    /// call that never dispatched: it started no clock, so nothing measured it.
    pub elapsed_millis: Option<u64>,
}

impl NotRunCall<'_> {
    /// Publish the live sequence for a call that never ran: `ToolStarted` (unless
    /// the caller already published it), then `ToolCompleted` carrying the
    /// outcome's kind and message.
    ///
    /// The cancel arm's `stop` and the doom stop both fail the dispatch before
    /// `on_outcome` fires — nothing settles the call's started record — so this
    /// completion is its only settle. A permission denial is not this family: it
    /// skips the call, and rig reports the skipped outcome, so its settle belongs
    /// to `settle_outcome` alone.
    ///
    /// The executor's cancel arm shares this shape for the batch's siblings the
    /// stop left undispatched. Those calls never dispatched, so no started record
    /// precedes them and the emitter publishes it here (`NotRunStart::Publish`).
    ///
    /// The gate card content rides the gate's own record, never this pair: a
    /// `PermissionRecord` is the call's card, and the drawer joins it by the call
    /// id it names.
    pub(crate) async fn emit(&self, stream: &Stream, outcome: NotRunOutcome) {
        let publish_start = matches!(self.start, NotRunStart::Publish);
        if publish_start {
            let _ = stream.publish(SessionRecord::Tool(ToolRecord::Started {
                call: StreamToolCall::new(self.tool_name, self.source, self.arguments),
            }));
        }
        let message = match outcome {
            NotRunOutcome::Cancelled => CANCELLED_DISPATCH_MESSAGE,
        };
        let _ = stream.publish(SessionRecord::Tool(ToolRecord::Completed {
            call: StreamToolCall::new(self.tool_name, self.source, self.arguments),
            outcome: StreamToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord {
                    kind: StreamToolErrorKind::Cancelled,
                    message: message.to_string(),
                    details: None,
                },
            },
            elapsed_millis: self.elapsed_millis,
        }));
    }
}

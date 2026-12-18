//! The payload each record makes: the record's own data, mapped at dispatch.
//!
//! Raw arguments, counts, deltas, and the record's enumerated classification —
//! never a rendered string and never a truncated copy. A plugin derives its own
//! display from this data.

// region:    --- Modules

use agnt_kernel::bus::{AgentEvent, LifecycleEvent as SessionEvent, SessionRecord};
use agnt_kernel::records::{
    AutoResolution, CompactionSource, InferenceRecord, PermissionRecord, ToolCall, ToolErrorKind,
    ToolOutcome, ToolRecord, ToolSource, ToolStatus,
};
use serde_json::{Value, json};

use crate::plugin::events::{LifecycleContext, LifecycleEvent};

use super::TurnFold;

// endregion: --- Modules

// region:    --- Types

/// The name each enumerated classification travels as on the plugin wire.
///
/// The plugin protocol's own vocabulary, so the layer that emits it owns the
/// mapping, and a caller reads it as a method on the variant it holds instead of a
/// free table it has to remember to reach. Each impl below is for a kernel enum
/// this layer emits, so dispatch is static — the concrete enum is known at every
/// call site and nothing goes through a vtable.
///
/// A payload's other fields are the record's data; this trait names only the
/// enumerated classification it carries, never a label chosen for a reader.
pub(crate) trait WireName {
    /// The wire name of this classification.
    fn wire_name(&self) -> &'static str;
}

// endregion: --- Types

// region:    --- Lifecycle Events

/// The notification one lifecycle record names, and the payload its own data
/// makes.
///
/// No identity is written here: the observer stamps the session's snapshot at each
/// dispatch, so a record's stamps and switch targets are payload data a plugin
/// reads, never the source of the identity a later event carries.
pub(crate) fn session_event(
    event: SessionEvent,
    context: &mut LifecycleContext,
    turn: &mut TurnFold,
) -> Option<LifecycleEvent> {
    // A payload belongs to the event it was read with: a record that names no
    // notification leaves nothing behind for the next one.
    context.payload = Value::Null;
    match event {
        SessionEvent::TurnStarted { prompt, task_id } => {
            context.prompt = prompt;
            *turn = TurnFold::default();
            context.payload = json!({ "task_id": task_id });
            Some(LifecycleEvent::TurnStarted)
        }
        SessionEvent::TurnCompleted { duration_ms, .. } => {
            // The counts folded from the stream; the wall clock is the one fact
            // only the turn's own end knows.
            context.payload = turn.payload(duration_ms);
            Some(LifecycleEvent::TurnCompleted)
        }
        SessionEvent::SessionStarted {
            session_id,
            hydrated,
        } => {
            context.payload = json!({ "session_id": session_id, "hydrated": hydrated });
            context.session_id = session_id;
            Some(LifecycleEvent::SessionStarted)
        }
        SessionEvent::SessionEnded {
            session_id,
            input_tokens,
            output_tokens,
            total_tokens,
            cost,
            cost_complete,
        } => {
            context.payload = json!({
                "session_id": session_id,
                "input_tokens": input_tokens,
                "output_tokens": output_tokens,
                "total_tokens": total_tokens,
                "cost": cost,
                "cost_complete": cost_complete,
            });
            Some(LifecycleEvent::SessionEnded)
        }
        SessionEvent::SessionSwitched { to, .. } => {
            context.session_id = to;
            None
        }
        SessionEvent::AgentSwitched { from, to } => {
            context.payload = json!({ "from": from, "to": to });
            Some(LifecycleEvent::AgentSwitched)
        }
        SessionEvent::ModelSwitched { from, to } => {
            context.payload = json!({ "from": from, "to": to });
            Some(LifecycleEvent::ModelSwitched)
        }
        SessionEvent::CompactionStarted { source } => {
            context.payload = json!({ "source": source.wire_name() });
            Some(LifecycleEvent::CompactionStarted)
        }
        SessionEvent::CompactionCompleted { source, summary } => {
            // The whole summary: truncating it is the drawer's decision, never
            // the producer's.
            context.payload = json!({
                "source": source.wire_name(),
                "summary": summary,
            });
            Some(LifecycleEvent::CompactionCompleted)
        }
        SessionEvent::CompactionFailed { source, message } => {
            context.payload = json!({
                "source": source.wire_name(),
                "message": message,
            });
            Some(LifecycleEvent::CompactionFailed)
        }
        _ => None,
    }
}

/// The notification one stream record names, and the payload its own data makes.
///
/// The turn's counts accumulate here; the turn's end that dispatches
/// [`LifecycleEvent::TurnCompleted`] arrives on the spine, because the stream ring
/// is lossy and a turn's end that was dropped would never be re-derived.
pub(crate) fn stream_event(
    record: &SessionRecord,
    context: &mut LifecycleContext,
    turn: &mut TurnFold,
) -> Option<LifecycleEvent> {
    // Same contract as `session_event`: a payload never outlives its record.
    context.payload = Value::Null;
    match record {
        SessionRecord::Tool(ToolRecord::Started { call, .. }) => {
            turn.add_tool_call();
            context.payload = tool_started_payload(call);
            Some(LifecycleEvent::ToolStarted)
        }
        SessionRecord::Tool(ToolRecord::Completed { call, outcome, .. }) => {
            context.payload = tool_completed_payload(call, outcome);
            Some(LifecycleEvent::ToolCompleted)
        }
        SessionRecord::Inference(InferenceRecord::Completed { usage }) => {
            turn.add_usage(usage);
            None
        }
        _ => None,
    }
}

// endregion: --- Lifecycle Events

// region:    --- Agent Events

/// The notification one process-wide agent record names, and the payload its own
/// data makes.
pub(super) fn agent_event(event: AgentEvent, context: &mut LifecycleContext) -> LifecycleEvent {
    match event {
        AgentEvent::Started { mode } => {
            context.payload = json!({ "mode": mode });
            LifecycleEvent::AgentStarted
        }
        AgentEvent::Shutdown { reason } => {
            context.payload = json!({ "reason": reason });
            LifecycleEvent::AgentStopped
        }
    }
}

// endregion: --- Agent Events

// region:    --- Tool Payloads

/// The raw data of a dispatched call: its identity, its origin, and the arguments
/// exactly as the model sent them.
fn tool_started_payload(call: &ToolCall) -> Value {
    json!({
        "name": call.name.0,
        "source": call.source.wire_name(),
        "arguments": call.arguments,
    })
}

/// The raw data of a settled call: the dispatched fields plus its disposition and
/// the content it produced.
fn tool_completed_payload(call: &ToolCall, outcome: &ToolOutcome) -> Value {
    json!({
        "name": call.name.0,
        "source": call.source.wire_name(),
        "arguments": call.arguments,
        "success": outcome.status() == ToolStatus::Success,
        "error_kind": outcome.error().map(|error| error.kind.wire_name()),
        "message": outcome.error().map(|error| &error.message),
    })
}

// endregion: --- Tool Payloads

// region:    --- Permission Payloads

/// The notification one gate record names, and the payload its own data makes.
///
/// The dispositions lane has its own entry point because the record no longer
/// rides the stream; the mapping it reaches is the same one, so the six beats a
/// plugin sees are unchanged.
pub(crate) fn disposition_event(
    record: &PermissionRecord,
    context: &mut LifecycleContext,
) -> Option<LifecycleEvent> {
    // Same contract as `stream_event`: a payload never outlives its record.
    context.payload = permission_payload(record);
    Some(permission_event(record))
}

/// The notification one authorization record names: one variant each, so the
/// match is exhaustive and a new record fails to compile here.
fn permission_event(record: &PermissionRecord) -> LifecycleEvent {
    match record {
        PermissionRecord::Requested { .. } => LifecycleEvent::PermissionRequested,
        PermissionRecord::Decided { .. } => LifecycleEvent::PermissionDecisionSubmitted,
        PermissionRecord::TimedOut { .. } => LifecycleEvent::PermissionDecisionTimedOut,
        PermissionRecord::Ignored { .. } => LifecycleEvent::PermissionDecisionIgnored,
        PermissionRecord::Cancelled { .. } => LifecycleEvent::PermissionRequestCancelled,
        PermissionRecord::AutoResolved { .. } => LifecycleEvent::PermissionAutoResolved,
    }
}

/// The raw data of one authorization record, field for field.
///
/// No rendered label and no derived name rides here: `tool_key` is the call's own
/// identity and `source` is its enumerated origin, so a plugin derives whatever
/// text it prints.
fn permission_payload(record: &PermissionRecord) -> Value {
    match record {
        PermissionRecord::Requested {
            request_id,
            call,
            rule_identity,
            scope,
            pattern,
            target_field,
            mode,
            summary,
            ..
        } => json!({
            "request_id": request_id.as_str(),
            "tool_key": call.id().as_str(),
            "source": call.source.wire_name(),
            "mode": mode,
            "matched_rule_identity": rule_identity,
            "scope": scope,
            "target_field": target_field,
            "pattern": pattern,
            "summary": summary,
        }),
        PermissionRecord::Decided {
            request_id,
            decision,
            rule_identity,
        } => json!({
            "request_id": request_id.as_str(),
            "decision": decision.as_str(),
            "matched_rule_identity": rule_identity,
        }),
        PermissionRecord::TimedOut { request_id } => {
            json!({ "request_id": request_id.as_str() })
        }
        PermissionRecord::Ignored { request_id, reason } => json!({
            "request_id": request_id.as_str(),
            "reason": reason,
        }),
        PermissionRecord::Cancelled {
            request_id,
            rule_identity,
        } => json!({
            "request_id": request_id.as_str(),
            "matched_rule_identity": rule_identity,
        }),
        PermissionRecord::AutoResolved {
            rule_identity,
            action,
            reason,
            ..
        } => json!({
            "matched_rule_identity": rule_identity,
            "action": action.wire_name(),
            "reason": reason,
        }),
    }
}

// endregion: --- Permission Payloads

// region:    --- Implementations

/// The wire name of a tool's origin: the enumerated classification, not a label.
impl WireName for ToolSource {
    fn wire_name(&self) -> &'static str {
        match self {
            Self::Closure => "closure",
            Self::Builtin => "builtin",
            Self::Mcp => "mcp",
            Self::Unknown => "unknown",
        }
    }
}

/// The wire name of why a call has no result.
impl WireName for ToolErrorKind {
    fn wire_name(&self) -> &'static str {
        match self {
            Self::InvalidArgs => "invalid_args",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::NotFound => "not_found",
            Self::PermissionDenied => "permission_denied",
            Self::RateLimited => "rate_limited",
            Self::Provider => "provider",
            Self::Network => "network",
            Self::Other => "other",
            Self::ToolResultError => "tool_result_error",
            Self::Denied => "denied",
        }
    }
}

/// The wire name of a policy's resolution.
impl WireName for AutoResolution {
    fn wire_name(&self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}

/// The wire name of a compaction's origin.
impl WireName for CompactionSource {
    fn wire_name(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Manual => "manual",
        }
    }
}

// endregion: --- Implementations

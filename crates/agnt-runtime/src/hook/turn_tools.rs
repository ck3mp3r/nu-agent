//! Turn tool log concern.
//!
//! Records every tool call a turn dispatches and the result each call settles
//! with. A stop drops the in-flight batch from rig's history, so the persist
//! path reads this log after the turn to keep the calls and their settled
//! results that the history no longer carries.

use std::sync::{Mutex, MutexGuard, PoisonError};

use agnt_kernel::PermissionRecord;

use crate::session::tool_status::ToolStatus;
use crate::types::{
    AssistantContent, CallId, Message, ToolCall, ToolFunction, ToolName, UserContent,
};

// region:    --- Types

/// One tool call a turn dispatched, with the result it settled with.
///
/// `result`, `success`, and `error_kind` stay `None` until the call's outcome
/// arrives. A call the turn stopped before it settled keeps them `None`.
///
/// `status` is the call's structural classification, built as a variant when
/// the outcome settles. `error_kind` is the handler's own vocabulary, carried
/// for the display and the LLM-facing text: it is never read as a status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnToolRecord {
    /// The call the model emitted, as the dispatch and its outcome carry it.
    pub call_id: CallId,
    /// The tool the call targets.
    pub name: ToolName,
    /// The JSON arguments the dispatch carried.
    pub arguments: String,
    /// The rendered result text, once the call settled.
    pub result: Option<String>,
    /// The structural success verdict, once the call settled.
    pub success: Option<bool>,
    /// The error kind, when the settled result carried an error.
    pub error_kind: Option<String>,
    /// The structural status the outcome settled with.
    pub status: Option<ToolStatus>,
    /// The gate narration the call produced, when it gated: the permission
    /// facts the store keeps. The rendered `preview` is stripped at write time
    /// — a replay derives the card again rather than reads it back — so this is
    /// the record's facts, not its content.
    pub gate: Option<PermissionRecord>,
}

/// What a settled call carries: the result the dispatch produced, the
/// structural verdicts it settled with, and the handler's own error kind.
///
/// `status` is the variant built at the set point and `error_kind` is the
/// handler's vocabulary; the two never substitute for one another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledToolCall {
    /// The rendered result text.
    pub result: String,
    /// The structural success verdict.
    pub success: bool,
    /// The structural status the call settled with.
    pub status: ToolStatus,
    /// The handler's error kind, when the result carried one.
    pub error_kind: Option<String>,
}

impl SettledToolCall {
    /// A settled call from the facts every dispatch produces.
    pub fn new(result: impl Into<String>, success: bool, status: ToolStatus) -> Self {
        Self {
            result: result.into(),
            success,
            status,
            error_kind: None,
        }
    }

    /// The same call, carrying the handler's error kind.
    pub fn with_error_kind(mut self, error_kind: Option<String>) -> Self {
        self.error_kind = error_kind;
        self
    }
}

/// Accumulates a turn's tool records in dispatch order.
///
/// The hook records into it; the executor reads it after the turn through the
/// `Arc` it cloned before the hook moved into the agent builder.
#[derive(Debug, Default)]
pub struct TurnToolLog {
    records: Mutex<Vec<TurnToolRecord>>,
}

// endregion: --- Types

// region:    --- TurnToolLog

impl TurnToolLog {
    /// Record a dispatched call.
    ///
    /// A call already recorded keeps its record: one call id is one record,
    /// so a dispatch that fires twice for the same call cannot duplicate it.
    pub fn record_call(&self, call_id: CallId, name: ToolName, arguments: impl Into<String>) {
        let mut records = self.lock_records();
        if records.iter().any(|record| record.call_id == call_id) {
            return;
        }
        records.push(TurnToolRecord {
            call_id,
            name,
            arguments: arguments.into(),
            result: None,
            success: None,
            error_kind: None,
            status: None,
            gate: None,
        });
    }

    /// Record the result of the call `call_id` answers.
    ///
    /// The result lands on the record the call's dispatch made. A result whose
    /// call was never recorded appends a record carrying the result fields, so
    /// a settled result is never dropped for want of a dispatch.
    pub fn record_result(
        &self,
        call_id: CallId,
        name: ToolName,
        arguments: impl Into<String>,
        settled: SettledToolCall,
    ) {
        let mut records = self.lock_records();
        if let Some(record) = records.iter_mut().find(|record| record.call_id == call_id) {
            record.result = Some(settled.result);
            record.success = Some(settled.success);
            record.error_kind = settled.error_kind;
            record.status = Some(settled.status);
            return;
        }
        records.push(TurnToolRecord {
            call_id,
            name,
            arguments: arguments.into(),
            result: Some(settled.result),
            success: Some(settled.success),
            error_kind: settled.error_kind,
            status: Some(settled.status),
            gate: None,
        });
    }

    /// Attach the gate narration the call `call_id` produced.
    ///
    /// The resolver that minted the record hands it here, keyed by the call id
    /// the dispatch recorded, so the turn's settle carries the narration the
    /// call actually produced. A call the turn never dispatched keeps none:
    /// nothing reads a gate for a call that never ran.
    pub(crate) fn record_gate(&self, call_id: &CallId, gate: PermissionRecord) {
        let mut records = self.lock_records();
        if let Some(record) = records.iter_mut().find(|record| &record.call_id == call_id) {
            record.gate = Some(gate);
        }
    }

    /// The turn's records, in dispatch order.
    pub fn records(&self) -> Vec<TurnToolRecord> {
        self.lock_records().clone()
    }

    /// The record log, recovered if a recorder panicked mid-push.
    fn lock_records(&self) -> MutexGuard<'_, Vec<TurnToolRecord>> {
        self.records.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// endregion: --- TurnToolLog

// region:    --- Functions

/// The streamed calls the turn never dispatched, in streamed order.
///
/// `record_call` fires at the top of `on_dispatch`, before the cancel check,
/// so every dispatched call has a record. A batch's siblings that a stop left
/// unpolled have none: the streamed call whose id matches no record is the
/// call the turn never ran.
pub(crate) trait UndispatchedCalls {
    /// The streamed calls this record set does not name, in streamed order.
    fn undispatched(&self, streamed: &[ToolCall]) -> Vec<ToolCall>;
}

impl UndispatchedCalls for [TurnToolRecord] {
    fn undispatched(&self, streamed: &[ToolCall]) -> Vec<ToolCall> {
        streamed
            .iter()
            .filter(|call| !self.iter().any(|record| record.call_id == call.id))
            .cloned()
            .collect()
    }
}

/// What a stopped turn's record log answers about the delta it persists.
///
/// The record log is the only source of this: a stop drops the in-flight batch
/// from rig's history, so the delta the turn reports no longer carries every
/// call the turn really ran.
pub(crate) trait RecoveredCalls {
    /// The assistant tool-call blocks for every record whose call id `delta`
    /// does not carry.
    fn missing_calls(&self, delta: &[Message]) -> Vec<AssistantContent>;

    /// The `(call id, result text, is_error)` of every record that settled.
    fn settled_results(&self) -> Vec<(CallId, String, bool)>;
}

impl RecoveredCalls for [TurnToolRecord] {
    fn missing_calls(&self, delta: &[Message]) -> Vec<AssistantContent> {
        let present = delta_call_ids(delta);
        self.iter()
            .filter(|record| !present.contains(&record.call_id))
            .map(|record| {
                AssistantContent::ToolCall(ToolCall::new(
                    record.call_id.clone(),
                    ToolFunction::parse(record.name.clone(), &record.arguments),
                ))
            })
            .collect()
    }

    fn settled_results(&self) -> Vec<(CallId, String, bool)> {
        self.iter()
            .filter_map(|record| {
                let result = record.result.clone()?;
                Some((
                    record.call_id.clone(),
                    result,
                    record.success == Some(false),
                ))
            })
            .collect()
    }
}

/// Every call id `delta` already carries, as a call or as a result.
fn delta_call_ids(delta: &[Message]) -> std::collections::HashSet<CallId> {
    let mut present = std::collections::HashSet::new();
    for message in delta {
        match message {
            Message::Assistant(assistant) => {
                present.extend(assistant.tool_calls().map(|call| call.id.clone()));
            }
            Message::User { content } => {
                present.extend(content.iter().filter_map(|item| match item {
                    UserContent::ToolResult(result) => Some(result.call.clone()),
                    _ => None,
                }));
            }
            Message::System { .. } => {}
        }
    }
    present
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/hook/turn_tools.rs"]
mod turn_tools_test;

// endregion: --- Tests

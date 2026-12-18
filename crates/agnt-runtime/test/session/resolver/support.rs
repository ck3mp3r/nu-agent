//! Shared fixtures for the resolver test modules.
//!
//! Holds the imports and the helpers every topical resolver test file needs.
//! Sub-files pull them in with `use super::*;`.

pub(super) use crate::protocol::events::{
    CompactionRecord, InferenceId, InferenceRecord, NoticeKind, PromptRecord, SessionRecord,
    ToolOutcome, ToolRecord,
};
pub(super) use crate::session::resolver::StoredEntry;
pub(super) use crate::session::tool_status::{ToolErrorKindMap, ToolStatus, ToolStatusMap};
pub(super) use crate::types::{
    AssistantContent, AssistantMessage, CallId, Message, Text, ToolCall, ToolFunction, ToolName,
    ToolResult, ToolResultContent, UserContent,
};
pub(super) use rig_memory::summary_author;
pub(super) use serde_json::json;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The record log `messages` decode to, as a session that recorded no fact
/// decodes them: every call reads its stored verdict and no row carries a
/// stamp.
pub(super) fn convert_rig_messages_to_records(messages: &[Message]) -> Vec<SessionRecord> {
    let tool_results = std::collections::HashMap::new();
    let call_statuses = ToolStatusMap::new();
    let error_kinds = ToolErrorKindMap::new();
    let turns = std::collections::HashMap::new();
    let completions = std::collections::HashMap::new();
    let gates = std::collections::HashMap::new();
    let calls = super::resolver::CallFacts {
        results: &tool_results,
        statuses: &call_statuses,
        error_kinds: &error_kinds,
    };
    let mut drawn = std::collections::HashSet::new();
    let mut turn_open = false;
    messages
        .iter()
        .flat_map(|message| {
            super::resolver::hydrate_single_message(
                &StoredEntry::from(message.clone()),
                &calls,
                &turns,
                &completions,
                &gates,
                &mut drawn,
                &mut turn_open,
            )
        })
        .collect()
}

// -- Test Support

/// Decode `messages` into the record log, as a session with no recorded
/// statuses decodes them: every call reads its stored verdict.
pub(super) fn hydrate(messages: &[Message]) -> Vec<SessionRecord> {
    hydrate_with_statuses(messages, &ToolStatusMap::new())
}

/// Decode `messages` into the record log with the structural statuses
/// `statuses` carries.
pub(super) fn hydrate_with_statuses(
    messages: &[Message],
    statuses: &ToolStatusMap,
) -> Vec<SessionRecord> {
    let entries: Vec<StoredEntry> = messages.iter().cloned().map(StoredEntry::from).collect();
    hydrate_entries_with_statuses(&entries, statuses)
}

/// Decode `entries` into the record log, as a session with no recorded statuses
/// decodes them: every call reads its stored verdict.
pub(super) fn hydrate_entries(entries: &[StoredEntry]) -> Vec<SessionRecord> {
    hydrate_entries_with_statuses(entries, &ToolStatusMap::new())
}

/// Decode `entries` into the record log with the structural statuses `statuses`
/// carries.
pub(super) fn hydrate_entries_with_statuses(
    entries: &[StoredEntry],
    statuses: &ToolStatusMap,
) -> Vec<SessionRecord> {
    super::resolver::hydrate_transcript_records(
        entries,
        statuses,
        &ToolErrorKindMap::new(),
        &[],
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    )
}

/// Decode `entries` into the record log with the gate narration `gates`
/// carries, by call id.
pub(super) fn hydrate_entries_with_gates(
    entries: &[StoredEntry],
    gates: &std::collections::HashMap<String, agnt_kernel::PermissionRecord>,
) -> Vec<SessionRecord> {
    super::resolver::hydrate_transcript_records(
        entries,
        &ToolStatusMap::new(),
        &ToolErrorKindMap::new(),
        &[],
        &std::collections::HashMap::new(),
        gates,
    )
}

/// The transcript rows the log carries, in order: an inference call's framing
/// — its start, its deltas, its completion — collapses into the one row it is,
/// and the turn markers draw no row of their own.
pub(super) fn row_kinds(records: &[SessionRecord]) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for record in records {
        let kind = match record {
            SessionRecord::Inference(InferenceRecord::Started { .. }) => "assistant",
            SessionRecord::Inference(_) => continue,
            SessionRecord::Prompt(_) => "user",
            SessionRecord::Tool(ToolRecord::Started { .. }) => "tool",
            SessionRecord::Tool(ToolRecord::Completed { .. }) => continue,
            SessionRecord::Permission(_) => "gate",
            SessionRecord::Compaction(_) => "compaction",
            SessionRecord::Notice(_) => "system",
            SessionRecord::A2aTask(_) => "a2a",
            SessionRecord::Turn(_) | SessionRecord::Session(_) => continue,
        };
        kinds.push(kind);
    }
    kinds
}

/// Every record the log carries, named by variant, in order.
pub(super) fn log_kinds(records: &[SessionRecord]) -> Vec<&'static str> {
    records
        .iter()
        .map(|record| match record {
            SessionRecord::Inference(InferenceRecord::Started { .. }) => "started",
            SessionRecord::Inference(InferenceRecord::Chunk { .. }) => "chunk",
            SessionRecord::Inference(InferenceRecord::ReasoningChunk { .. }) => "reasoning_chunk",
            SessionRecord::Inference(InferenceRecord::ReasoningSettled { .. }) => "reasoning",
            SessionRecord::Inference(InferenceRecord::Completed { .. }) => "completed",
            SessionRecord::Inference(InferenceRecord::Stopped { .. }) => "stopped",
            SessionRecord::Prompt(_) => "prompt",
            SessionRecord::Tool(ToolRecord::Started { .. }) => "tool_started",
            SessionRecord::Tool(ToolRecord::Completed { .. }) => "tool_completed",
            SessionRecord::Permission(_) => "gate",
            SessionRecord::Compaction(_) => "compaction",
            SessionRecord::Notice(_) => "notice",
            SessionRecord::A2aTask(_) => "a2a",
            SessionRecord::Turn(_) => "turn",
            SessionRecord::Session(_) => "session",
        })
        .collect()
}

/// The prompt rows the log carries, in order.
pub(super) fn prompts(records: &[SessionRecord]) -> Vec<&PromptRecord> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt),
            _ => None,
        })
        .collect()
}

/// The completion outcomes the log carries, in order.
pub(super) fn outcomes(records: &[SessionRecord]) -> Vec<&ToolOutcome> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Completed { outcome, .. }) => Some(outcome),
            _ => None,
        })
        .collect()
}

/// The calls the log starts, in order.
pub(super) fn started_calls(records: &[SessionRecord]) -> Vec<&agnt_kernel::ToolCall> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Started { call }) => Some(call),
            _ => None,
        })
        .collect()
}

/// The name of each call the log starts, in order.
pub(super) fn call_names(records: &[SessionRecord]) -> Vec<&str> {
    started_calls(records)
        .iter()
        .map(|call| call.name.0.as_str())
        .collect()
}

/// The text each assistant row carries, in order: the aggregate of its one
/// chunk.
pub(super) fn assistant_texts(records: &[SessionRecord]) -> Vec<&str> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Inference(InferenceRecord::Chunk { delta, .. }) => Some(delta.as_str()),
            _ => None,
        })
        .collect()
}

/// The compaction summaries the log carries, in order.
pub(super) fn compaction_summaries(records: &[SessionRecord]) -> Vec<&str> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Compaction(CompactionRecord::Completed { summary, .. }) => {
                Some(summary.as_str())
            }
            _ => None,
        })
        .collect()
}

/// The reasoning blocks the log settled, in order: the text and the flag of
/// each.
pub(super) fn reasoning_blocks(records: &[SessionRecord]) -> Vec<(Option<&str>, bool)> {
    records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Inference(InferenceRecord::ReasoningSettled {
                thinking,
                redacted,
                ..
            }) => Some((thinking.as_deref(), *redacted)),
            _ => None,
        })
        .collect()
}

/// The two logs with their minted inference identities renumbered onto one
/// shared sequence, in the order each call first appears.
///
/// The kernel mints every inference id per process, so two decodes of the same
/// facts name the same calls by different values. What the logs must agree on
/// is which record belongs to which call: each call takes the shared id at its
/// first-appearance ordinal, and the minted value is discarded.
pub(super) fn shared_inference_ids(
    left: &[SessionRecord],
    right: &[SessionRecord],
) -> (Vec<SessionRecord>, Vec<SessionRecord>) {
    let left_ids = distinct_inferences(left);
    let right_ids = distinct_inferences(right);
    let shared: Vec<InferenceId> = (0..left_ids.len().max(right_ids.len()))
        .map(|_| InferenceId::mint())
        .collect();
    (
        renumbered(left, &pairing(&left_ids, &shared)),
        renumbered(right, &pairing(&right_ids, &shared)),
    )
}

/// Build [assistant ToolCall, user ToolResult] messages for one call whose
/// result text is `text` and whose persisted `is_error` flag is `is_error`.
pub(super) fn tool_call_entries(call_id: &str, text: &str, is_error: bool) -> Result<Vec<Message>> {
    let name = ToolName::new("read_file")?;
    Ok(vec![
        Message::Assistant(AssistantMessage::new(vec![AssistantContent::ToolCall(
            ToolCall::new(
                CallId::from_wire(call_id),
                ToolFunction::new(name.clone(), json!({"path": "/tmp/test.txt"})),
            ),
        )])),
        Message::User {
            content: vec![UserContent::ToolResult(ToolResult {
                call: CallId::from_wire(call_id),
                name,
                content: vec![ToolResultContent::Text(Text::new(text))],
                is_error,
            })],
        },
    ])
}

// -- Renumbering

/// The inference each record belongs to, in log order, with each call named
/// once.
fn distinct_inferences(records: &[SessionRecord]) -> Vec<InferenceId> {
    let mut calls = Vec::new();
    for inference in records.iter().filter_map(inference_of) {
        if !calls.contains(&inference) {
            calls.push(inference);
        }
    }
    calls
}

/// The inference a record carries, when it belongs to a call.
fn inference_of(record: &SessionRecord) -> Option<InferenceId> {
    match record {
        SessionRecord::Inference(InferenceRecord::Started { inference })
        | SessionRecord::Inference(InferenceRecord::Chunk { inference, .. })
        | SessionRecord::Inference(InferenceRecord::ReasoningChunk { inference, .. })
        | SessionRecord::Inference(InferenceRecord::ReasoningSettled { inference, .. }) => {
            Some(*inference)
        }
        _ => None,
    }
}

/// The map from each of `calls` to the shared id at its ordinal.
fn pairing(
    calls: &[InferenceId],
    shared: &[InferenceId],
) -> std::collections::HashMap<InferenceId, InferenceId> {
    calls.iter().copied().zip(shared.iter().copied()).collect()
}

/// `records` with every inference identity read through `ids`.
fn renumbered(
    records: &[SessionRecord],
    ids: &std::collections::HashMap<InferenceId, InferenceId>,
) -> Vec<SessionRecord> {
    let shared = |inference: InferenceId| ids.get(&inference).copied().unwrap_or(inference);
    records
        .iter()
        .map(|record| match record {
            SessionRecord::Inference(InferenceRecord::Started { inference }) => {
                SessionRecord::Inference(InferenceRecord::Started {
                    inference: shared(*inference),
                })
            }
            SessionRecord::Inference(InferenceRecord::Chunk {
                inference,
                delta,
                aggregated,
            }) => SessionRecord::Inference(InferenceRecord::Chunk {
                inference: shared(*inference),
                delta: delta.clone(),
                aggregated: aggregated.clone(),
            }),
            SessionRecord::Inference(InferenceRecord::ReasoningChunk {
                inference,
                delta,
                aggregated,
            }) => SessionRecord::Inference(InferenceRecord::ReasoningChunk {
                inference: shared(*inference),
                delta: delta.clone(),
                aggregated: aggregated.clone(),
            }),
            SessionRecord::Inference(InferenceRecord::ReasoningSettled {
                inference,
                thinking,
                redacted,
                elapsed_millis,
            }) => SessionRecord::Inference(InferenceRecord::ReasoningSettled {
                inference: shared(*inference),
                thinking: thinking.clone(),
                redacted: *redacted,
                elapsed_millis: *elapsed_millis,
            }),
            other => other.clone(),
        })
        .collect()
}

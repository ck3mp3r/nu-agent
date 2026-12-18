//! The records stream: each entry the store kept, decoded into the record log a
//! surface folds.

// region:    --- Modules

use std::collections::{HashMap, HashSet};

use agnt_kernel::{
    A2aTaskRecord, CompactionRecord, NoticeKind, NoticeRecord, PermissionRecord, PromptRecord,
    PromptStamps, SessionRecord, ToolCall, ToolRecord, ToolSource,
};
use agnt_storage::TurnFacts;

use super::composition::{compaction_summary, reasoning_settled, text_completion, turn_boundary};
use super::{CallFacts, StoredEntry};
use crate::session::tool_status::{ToolErrorKindMap, ToolStatus, ToolStatusMap, recorded_outcome};
use crate::types::{AssistantContent, CallId, Message, UserContent};

// endregion: --- Modules

// region:    --- Conversion

/// The record log a session's reload yields: the store's entries decoded once,
/// with the facts the settle recorded joined in.
///
/// Each entry is delegated to `hydrate_single_message`. The log is the one
/// vocabulary a live turn publishes, so a surface folds a reloaded session
/// through the reducer a live turn takes and the two cannot disagree. A
/// compaction summary replays as the summary text, stripped of rig-memory's
/// storage frame by `SummaryState::read`, so a resumed log draws the same block
/// the live compaction emitted.
///
/// # Arguments
/// * `entries` - The conversation's entries, as rig reads them: message plus
///   the author the store recorded
/// * `statuses` - The structural status of every call the session's store
///   carries, by call
/// * `error_kinds` - The failure classification every call the session's store
///   recorded settled with, by call
/// * `turns` - The session's settled turns: the recorded submit instant and the
///   identities each turn ran under
/// * `completions` - The A2A completion record each of the session's turns
///   carried, by turn
/// * `gates` - The gate narration the store kept, by call. It replays as facts;
///   the card's content is the replay boundary's to derive.
///
/// # Returns
/// The `SessionRecord`s the transcript folds from, in store order
pub fn hydrate_transcript_records(
    entries: &[StoredEntry],
    statuses: &ToolStatusMap,
    error_kinds: &ToolErrorKindMap,
    turns: &[TurnFacts],
    completions: &HashMap<i64, A2aTaskRecord>,
    gates: &HashMap<String, PermissionRecord>,
) -> Vec<SessionRecord> {
    // Pass 1: collect call_id → tool_name from all ToolCalls and call_id →
    //         result text from all ToolResults.
    let mut tool_names: HashMap<CallId, String> = HashMap::new();
    let mut tool_results: HashMap<CallId, String> = HashMap::new();
    for entry in entries {
        match &entry.message {
            Message::Assistant(assistant) => {
                let content = &assistant.content;
                for item in content.iter() {
                    if let AssistantContent::ToolCall(tc) = item {
                        tool_names.insert(tc.id.clone(), tc.function.name.to_string());
                    }
                }
            }
            Message::User { content } => {
                for item in content.iter() {
                    if let UserContent::ToolResult(tr) = item
                        && let Some(text) = result_text(tr)
                    {
                        tool_results.insert(tr.call.clone(), text);
                    }
                }
            }
            _ => {}
        }
    }
    // Pass 1b: resolve each result's status into the map. A result whose call id
    //          has no matching ToolCall gets no entry — the same guard the
    //          ToolResult branch applies. The status is the one the store
    //          carries; a row with no recorded status keeps the stored
    //          `is_error` verdict. No display is derived here: the surface
    //          derives every row from the snapshot it is handed, exactly as the
    //          live turn does.
    let mut call_statuses: ToolStatusMap = HashMap::new();
    for entry in entries {
        let Message::User { content } = &entry.message else {
            continue;
        };
        for item in content.iter() {
            let UserContent::ToolResult(tr) = item else {
                continue;
            };
            let Some(_tool_name) = tool_names.get(&tr.call) else {
                continue;
            };
            let status = match statuses.get(&tr.call.to_string()).copied() {
                Some(status) => status,
                None if tr.is_error => ToolStatus::Failed,
                None => ToolStatus::Success,
            };
            call_statuses.insert(tr.call.to_string(), status);
        }
    }
    // Pass 2: decode the entries into the record log. A record carries the call
    // and its result as data; the surface derives the display, exactly as it
    // does for a live turn.
    let turns_by_seq: HashMap<i64, &TurnFacts> =
        turns.iter().map(|turn| (turn.turn_seq, turn)).collect();
    let calls = CallFacts {
        results: &tool_results,
        statuses: &call_statuses,
        error_kinds,
    };
    // The turns whose completion record the log already drew: the record
    // belongs to the turn, so the first text part the decode meets answers it
    // and every later part of that turn draws nothing.
    let mut drawn: HashSet<i64> = HashSet::new();
    let mut turn_open = false;
    let mut records = Vec::new();
    for entry in entries {
        records.extend(hydrate_single_message(
            entry,
            &calls,
            &turns_by_seq,
            completions,
            gates,
            &mut drawn,
            &mut turn_open,
        ));
    }
    // The store persists messages, not turn boundaries: the turn the log left
    // open is complete.
    if turn_open {
        records.push(turn_boundary());
    }
    records
}

/// The record log one rig store entry decodes to.
///
/// The function maps rig messages onto the stream's own vocabulary — the call
/// and its result as records, the status typed by the map — and derives no
/// display:
/// - `Message::User { content }` with `UserContent::Text` → a prompt, or a compaction completion for a summary
/// - `Message::User { content }` with `UserContent::ToolResult` → nothing; the
///   result rides its call's completion
/// - `Message::Assistant(AssistantMessage { content, .. })` with `AssistantContent::Text` → one completion call carrying the text
/// - `Message::Assistant(AssistantMessage { content, .. })` with `AssistantContent::ToolCall` → the call's start, its gate, its completion
/// - `Message::Assistant(AssistantMessage { content, .. })` with `AssistantContent::Reasoning` → one completion call carrying the block
/// - `Message::System { content }` → a system notice
///
/// A prompt opens a turn, so one that arrives while a turn is still open closes
/// that turn first. `turn_open` carries the state across entries, so the
/// boundary lands where the live log puts it whatever entries the store
/// persisted.
///
/// A user text part whose turn joined a completion record draws that record and
/// marks the turn `drawn`; every later part of a turn already in `drawn` draws
/// nothing, so one turn yields one row whatever number of parts, or entries, its
/// user text was stored as. A turn that joined no record paints every part.
pub(crate) fn hydrate_single_message(
    entry: &StoredEntry,
    calls: &CallFacts<'_>,
    turns: &HashMap<i64, &TurnFacts>,
    completions: &HashMap<i64, A2aTaskRecord>,
    gates: &HashMap<String, PermissionRecord>,
    drawn: &mut HashSet<i64>,
    turn_open: &mut bool,
) -> Vec<SessionRecord> {
    let mut records = Vec::new();

    match &entry.message {
        Message::User { content } => {
            for item in content.iter() {
                // ToolResult, Image, etc. — skip
                let UserContent::Text(text) = item else {
                    continue;
                };
                if let Some(summary) = compaction_summary(&text.text, entry.author.as_ref()) {
                    records.push(SessionRecord::Compaction(CompactionRecord::Completed {
                        // The store persists the summary, not where the sweep came
                        // from: the replay names no source.
                        source: None,
                        summary,
                    }));
                    *turn_open = true;
                    continue;
                }
                // The record the entry's turn carried: that row is the peer
                // task's completion, never a prompt the model ran.
                let joined = entry
                    .turn_seq
                    .and_then(|seq| completions.get(&seq).map(|record| (seq, record)));
                // The record is a fact about the whole turn. Its first text part
                // answers it and marks the turn drawn; every later part of that
                // turn — in this entry or in the next entry the turn persisted —
                // draws nothing.
                if joined.is_some_and(|(seq, _)| !drawn.insert(seq)) {
                    continue;
                }
                // A whitespace-only part carries no fact: no row, and no turn.
                if text.text.trim().is_empty() {
                    continue;
                }
                if *turn_open {
                    records.push(turn_boundary());
                }
                match joined {
                    // The joined turn's row is the record it carried.
                    Some((_, record)) => records.push(SessionRecord::A2aTask(record.clone())),
                    // The prompt carries the facts its turn recorded: the true
                    // submit instant and the identities the turn ran under,
                    // verbatim. No turn, or a stamp the record cannot stand
                    // behind, carries nothing.
                    None => {
                        let (millis, model, agent) = entry_stamp(entry, turns);
                        records.push(SessionRecord::Prompt(PromptRecord {
                            text: text.text.clone(),
                            stamps: PromptStamps {
                                millis,
                                model,
                                agent,
                            },
                            // A replayed prompt belongs to no live dispatch: the
                            // task that ran it finished before the log was
                            // written.
                            task_id: None,
                        }));
                    }
                }
                *turn_open = true;
            }
        }
        Message::Assistant(assistant) => {
            for item in assistant.content.iter() {
                match item {
                    // A part with no text but whitespace draws no row: the store
                    // keeps a message, not its blanks.
                    AssistantContent::Text(text) if !text.text.trim().is_empty() => {
                        records.extend(text_completion(text.text.clone()));
                        *turn_open = true;
                    }
                    AssistantContent::ToolCall(tool_call) => {
                        // The raw arguments: the call's key half, and the data
                        // the drawer derives its line and its card from.
                        let arguments = serde_json::to_string(&tool_call.function.arguments)
                            .unwrap_or_else(|_| "{}".to_string());
                        let call = ToolCall::new(
                            tool_call.function.name.to_string(),
                            ToolSource::Unknown,
                            arguments,
                        );
                        // A call with no result at all carries no recorded
                        // status; the replay rule makes it a failed completion.
                        let status = calls
                            .statuses
                            .get(&tool_call.id.to_string())
                            .copied()
                            .unwrap_or(ToolStatus::Failed);
                        let result = calls
                            .results
                            .get(&tool_call.id)
                            .cloned()
                            .unwrap_or_default();
                        // The failure record the store kept: the classification
                        // it recorded, and the sentence the row's content face
                        // carries. A row that recorded no kind — a success, or
                        // one written before the column existed — keeps the
                        // defaults its status names.
                        let kind = calls.error_kinds.get(&tool_call.id.to_string()).copied();
                        let sentence = kind.map(|_| result.clone());
                        records.push(SessionRecord::Tool(ToolRecord::Started {
                            call: call.clone(),
                        }));
                        // The gate narration the store kept for this call, as
                        // facts: the card's content is the replay boundary's to
                        // derive.
                        if let Some(gate) = gates.get(&tool_call.id.to_string()) {
                            records.push(SessionRecord::Permission(gate.clone()));
                        }
                        records.push(SessionRecord::Tool(ToolRecord::Completed {
                            call,
                            outcome: recorded_outcome(status, result, kind, sentence),
                            // The store keeps no timing: a replayed row shows no
                            // elapsed.
                            elapsed_millis: None,
                        }));
                        *turn_open = true;
                    }
                    // The stored thinking block, as the records the log carries:
                    // its text (empty when withheld) and the flag. The rail is
                    // the row, so a withheld or text-less block still replays —
                    // the surface draws the placeholder.
                    AssistantContent::Reasoning(reasoning) => {
                        records.extend(reasoning_settled(&reasoning.text, reasoning.redacted));
                        *turn_open = true;
                    }
                    _ => {} // Image and other opaque parts
                }
            }
        }
        Message::System { content } => {
            // A persisted system line is transcript content: the one notice kind
            // a replay draws. An empty line carries no fact.
            let text = content.trim();
            if !text.is_empty() {
                records.push(SessionRecord::Notice(NoticeRecord {
                    kind: NoticeKind::System,
                    text: text.to_string(),
                }));
            }
        }
    }

    records
}

// endregion: --- Conversion

// region:    --- Support

/// The text a tool result carries: its parts joined in order, a structured part
/// as its JSON. An image part carries no text, so it contributes none.
fn result_text(result: &crate::types::ToolResult) -> Option<String> {
    crate::tools::limits::blocks_face(&result.content)
}

/// The footer facts one entry carries: the submit instant and the identities
/// of the turn that persisted it, verbatim.
///
/// The link is the entry's recorded turn, resolved through the join. An entry no
/// turn holds, or a turn whose recorded instant cannot stand behind a footer
/// (`<= 0`), carries nothing at all — never a partial row, never a re-derived
/// instant. Each identity passes through [`identity`]: a real value verbatim, an
/// empty or whitespace-only record as absent.
pub(super) fn entry_stamp(
    entry: &StoredEntry,
    turns: &HashMap<i64, &TurnFacts>,
) -> (Option<i64>, Option<String>, Option<String>) {
    let Some(turn) = entry.turn_seq.and_then(|seq| turns.get(&seq)).copied() else {
        return (None, None, None);
    };
    if turn.submitted_millis <= 0 {
        return (None, None, None);
    }
    (
        Some(turn.submitted_millis),
        identity(&turn.model),
        identity(&turn.agent),
    )
}

/// An identity fact as the entry carries it.
///
/// The record writes the empty string where a turn had no identity (a
/// persona-less turn records `agent = ""`), so emptiness is unknown, not a
/// segment: an empty or whitespace-only value becomes `None`. A real value
/// passes verbatim — the gate tests emptiness and never trims the value.
fn identity(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.to_string())
}

// endregion: --- Support

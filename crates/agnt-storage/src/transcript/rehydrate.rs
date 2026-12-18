//! The rehydration: a session's transcript rows as the record log they were folded
//! from.

// region:    --- Modules

use std::collections::{HashMap, HashSet};

use agnt_kernel::{
    A2aTaskRecord, CompactionRecord, InferenceId, InferenceRecord, NoticeKind, NoticeRecord,
    PromptRecord, PromptStamps, SessionRecord, ToolCall, ToolRecord, ToolSource, TurnRecord, Usage,
};

use crate::services::ToolCallStatus;
use crate::transcript::{TranscriptRecord, TranscriptRow};

// endregion: --- Modules

// region:    --- Types

/// The rows→records projection: the record log a session's transcript rows were
/// folded from.
///
/// The fold's other direction. The store answers a reload with the rows it kept,
/// and the surface that draws the reload folds one vocabulary — the record log a
/// live turn publishes. The projection derives data only: a row's kind is the
/// record it rebuilds, and no record states how it is drawn.
pub trait TranscriptRehydrate {
    /// The record log these rows carry, in row order, each bound to the turn it
    /// was folded under.
    ///
    /// `completions` answers the A2A completion record each turn carried, by
    /// turn: the row holds the peer task's identity and the turn holds the
    /// record.
    fn record_log(&self, completions: &HashMap<i64, A2aTaskRecord>) -> Vec<SessionRecord>;
}

/// The state one transcript projects through: the records in row order, the turn
/// the projection has reached, the turns whose completion record it has already
/// drawn, and whether a turn-opening block has been seen.
struct Log<'a> {
    records: Vec<SessionRecord>,
    completions: &'a HashMap<i64, A2aTaskRecord>,
    turn_seq: Option<i64>,
    answered: HashSet<i64>,
    turn_open: bool,
}

// endregion: --- Types

// region:    --- TranscriptRehydrate

impl TranscriptRehydrate for [TranscriptRecord] {
    fn record_log(&self, completions: &HashMap<i64, A2aTaskRecord>) -> Vec<SessionRecord> {
        let mut log = Log::new(completions);
        for record in self {
            log.push(record);
        }
        log.into_records()
    }
}

// endregion: --- TranscriptRehydrate

// region:    --- Log

impl<'a> Log<'a> {
    /// The projection of one session's rows.
    fn new(completions: &'a HashMap<i64, A2aTaskRecord>) -> Self {
        Self {
            records: Vec::new(),
            completions,
            turn_seq: None,
            answered: HashSet::new(),
            turn_open: false,
        }
    }

    /// Projects one row into the records it carries.
    fn push(&mut self, record: &TranscriptRecord) {
        self.change_turn(record.turn_seq());
        let turn_seq = record.turn_seq();
        match record.row() {
            TranscriptRow::User { content, stamp } => {
                // The record the row's turn carried: that row is the peer task's
                // completion, never the text the row holds. One turn draws one
                // record, so only its first user row answers.
                if let Some(completion) = turn_seq.and_then(|turn| {
                    self.completions
                        .get(&turn)
                        .map(|completion| (turn, completion.clone()))
                }) {
                    if self.answered.insert(completion.0) {
                        self.records.push(SessionRecord::A2aTask(completion.1));
                        self.turn_open = true;
                    }
                    return;
                }
                // The prompt carries the footer facts its turn recorded, exactly
                // as the store kept them. A replayed prompt belongs to no live
                // dispatch: the task that ran it finished before the row was
                // written.
                self.records.push(SessionRecord::Prompt(PromptRecord {
                    text: content.clone(),
                    stamps: PromptStamps {
                        millis: stamp.as_ref().map(|stamp| stamp.millis),
                        model: stamp.as_ref().and_then(|stamp| stamp.model.clone()),
                        agent: stamp.as_ref().and_then(|stamp| stamp.agent.clone()),
                    },
                    task_id: None,
                }));
                self.turn_open = true;
            }
            TranscriptRow::Assistant { content } => {
                self.push_answer(content);
                self.turn_open = true;
            }
            TranscriptRow::Reasoning { text, redacted } => {
                self.push_reasoning(text, *redacted);
                self.turn_open = true;
            }
            TranscriptRow::Tool {
                name,
                arguments,
                result,
                success,
                status,
                error_kind,
                // The executed name is the asked name: the fold writes the one
                // name a record carries on both sides.
                executed_name: _,
                // The call's identity is derived from its name and its
                // arguments, so the row's key is the derivation's answer.
                call_id: _,
            } => {
                self.push_call(
                    name,
                    arguments.as_deref(),
                    result.as_deref(),
                    *success,
                    *status,
                    error_kind.as_deref(),
                );
                self.turn_open = true;
            }
            TranscriptRow::Compaction { content } => {
                self.records
                    .push(SessionRecord::Compaction(CompactionRecord::Completed {
                        // The store persists the summary, not where the sweep came
                        // from: the replay names no source.
                        source: None,
                        summary: content.clone(),
                    }));
                self.turn_open = true;
            }
            TranscriptRow::System { content } => {
                self.records.push(SessionRecord::Notice(NoticeRecord {
                    kind: NoticeKind::System,
                    text: content.clone(),
                }));
            }
        }
    }

    /// Closes the log: the rows are written, not the turn boundaries, so the turn
    /// the rows left open is complete. A system line is transcript content and not
    /// a turn's work, so a transcript of lines alone closes nothing.
    fn into_records(mut self) -> Vec<SessionRecord> {
        if self.turn_open {
            self.records.push(turn_boundary());
        }
        self.records
    }

    /// Reaches the turn `turn_seq` names: a row published under another turn ends
    /// the turn the rows before it hold.
    fn change_turn(&mut self, turn_seq: Option<i64>) {
        if let (Some(previous), Some(current)) = (self.turn_seq, turn_seq)
            && previous != current
        {
            self.records.push(turn_boundary());
        }
        self.turn_seq = turn_seq.or(self.turn_seq);
    }

    /// The records one answer block is: its completion call opened, carrying the
    /// whole text in both fields, and completed with no totals — the store keeps
    /// the text, never the stream.
    fn push_answer(&mut self, text: &str) {
        let inference = InferenceId::mint();
        self.records
            .push(SessionRecord::Inference(InferenceRecord::Started {
                inference,
            }));
        self.records
            .push(SessionRecord::Inference(InferenceRecord::Chunk {
                inference,
                delta: text.to_owned(),
                aggregated: text.to_owned(),
            }));
        self.records
            .push(SessionRecord::Inference(InferenceRecord::Completed {
                usage: unrecorded_usage(),
            }));
    }

    /// The records one reasoning block is: its completion call opened, the block
    /// settled, and the call completed with no totals.
    ///
    /// A withheld block carries its flag and no text, so the replayed rail draws
    /// the placeholder rather than a spinner.
    fn push_reasoning(&mut self, text: &str, redacted: bool) {
        let inference = InferenceId::mint();
        self.records
            .push(SessionRecord::Inference(InferenceRecord::Started {
                inference,
            }));
        self.records.push(SessionRecord::Inference(
            InferenceRecord::ReasoningSettled {
                inference,
                thinking: (!text.is_empty()).then(|| text.to_owned()),
                redacted,
                // The store keeps the block, not its timing: a replayed rail
                // shows no elapsed.
                elapsed_millis: None,
            },
        ));
        self.records
            .push(SessionRecord::Inference(InferenceRecord::Completed {
                usage: unrecorded_usage(),
            }));
    }

    /// The records one call's row is: the call dispatched, and the completion it
    /// settled with.
    ///
    /// The disposition is the row's recorded status; a row that recorded none
    /// settled with no verdict, and the call replays as the failure that rule
    /// names.
    ///
    /// The failure's classification is the row's recorded name, parsed here and
    /// only here. A row that recorded none — a success, or one written before the
    /// column existed — replays the fallback its disposition carries, and a name
    /// the vocabulary does not state is read the same way, exactly as the store's
    /// fact table reads a classification it can no longer name. The sentence the
    /// failure replays is the result text the row kept, because no record column
    /// holds the producer's own message.
    fn push_call(
        &mut self,
        name: &str,
        arguments: Option<&str>,
        result: Option<&str>,
        success: Option<bool>,
        status: Option<ToolCallStatus>,
        error_kind: Option<&str>,
    ) {
        let call = ToolCall::new(
            name.to_owned(),
            ToolSource::Unknown,
            arguments.unwrap_or_default(),
        );
        let disposition = status
            .or_else(|| {
                success.map(|success| {
                    if success {
                        ToolCallStatus::Success
                    } else {
                        ToolCallStatus::Failed
                    }
                })
            })
            .unwrap_or(ToolCallStatus::Failed);
        let kind = error_kind.and_then(|name| name.parse().ok());
        let outcome = disposition.outcome(result.unwrap_or_default().to_owned(), kind);
        self.records.push(SessionRecord::Tool(ToolRecord::Started {
            call: call.clone(),
        }));
        self.records
            .push(SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                // The store keeps no timing: a replayed row shows no elapsed.
                elapsed_millis: None,
            }));
    }
}

// endregion: --- Log

// region:    --- Support

/// The turn-at-rest marker the log carries.
///
/// The wall clock is the one figure a reload cannot reconstruct, and it reports
/// zero.
fn turn_boundary() -> SessionRecord {
    SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 })
}

/// The totals a reloaded call reports: none. The store keeps no usage, and an
/// absent total stays absent rather than collapsing to zero.
fn unrecorded_usage() -> Usage {
    Usage {
        input_tokens: 0,
        output_tokens: 0,
        total_tokens: None,
        reasoning_tokens: None,
        // A reloaded call carries no price: the store recorded the totals, not
        // what the call cost.
        cost: None,
        cost_complete: false,
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/transcript/rehydrate/rows.rs"]
mod rows_test;

#[cfg(test)]
#[path = "../../test/transcript/rehydrate/support.rs"]
mod support;

#[cfg(test)]
#[path = "../../test/transcript/rehydrate/turns.rs"]
mod turns_test;

// endregion: --- Tests

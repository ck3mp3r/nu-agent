//! The fold: a session's stream records as the transcript rows it is kept as.

// region:    --- Modules

use std::collections::HashMap;

use agnt_kernel::{
    CompactionRecord, InferenceId, InferenceRecord, NoticeKind, PromptRecord, SessionRecord,
    ToolCall, ToolOutcome, ToolRecord,
};

use crate::services::ToolCallStatus;
use crate::transcript::{TranscriptRecord, TranscriptRow, TranscriptStamp};

// endregion: --- Modules

// region:    --- Types

/// The stream→transcript fold: the rows a session's record log is kept as.
///
/// The log is the one vocabulary a live turn publishes and a reload decodes, so
/// the store folds either into the same rows. The fold derives data only: what a
/// row is drawn as stays the drawer's derivation, and a record that carries no
/// transcript content — a gate narration, a lifecycle step — folds to no row.
pub trait TranscriptFold {
    /// The transcript rows this log folds to, in fold order, each bound to the
    /// turn it was published under.
    fn transcript_rows(&self, session_id: &str) -> Vec<TranscriptRecord>;
}

/// The block an open inference call writes its row into.
///
/// A call's deltas accumulate into one block, so the fold keys the block by the
/// call and writes the accumulated text once per record; the block a call opened
/// keeps its position however many deltas follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Block {
    /// The call's answer text.
    Answer(InferenceId),
    /// The call's settled reasoning.
    Reasoning(InferenceId),
}

/// The state one log folds through: the rows in fold order, the turn the fold has
/// reached, and the row each open block or call already holds.
struct Fold {
    session_id: String,
    records: Vec<TranscriptRecord>,
    turn_seq: i64,
    blocks: HashMap<Block, usize>,
    calls: HashMap<String, usize>,
}

// endregion: --- Types

// region:    --- TranscriptFold

impl TranscriptFold for [SessionRecord] {
    fn transcript_rows(&self, session_id: &str) -> Vec<TranscriptRecord> {
        let mut fold = Fold::new(session_id);
        for record in self {
            fold.push(record);
        }
        fold.records
    }
}

// endregion: --- TranscriptFold

// region:    --- Fold

impl Fold {
    /// The fold of one session's log, opened at its first turn.
    fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_owned(),
            records: Vec::new(),
            // The log's records belong to the turn they were published under, and
            // the turn boundary is the marker a settled turn leaves: the log opens
            // on the first turn and each boundary ends the one it closes.
            turn_seq: 1,
            blocks: HashMap::new(),
            calls: HashMap::new(),
        }
    }

    /// Folds one record into the rows it carries.
    fn push(&mut self, record: &SessionRecord) {
        match record {
            SessionRecord::Prompt(prompt) => {
                self.push_row(TranscriptRow::from_prompt(prompt));
            }
            SessionRecord::Inference(inference) => self.push_inference(inference),
            SessionRecord::Tool(tool) => self.push_tool(tool),
            SessionRecord::Compaction(CompactionRecord::Completed { summary, .. }) => {
                self.push_row(TranscriptRow::Compaction {
                    content: summary.clone(),
                });
            }
            // A persisted system line is transcript content. A transient warning
            // is footer state that is never persisted, and a turn error ends the
            // turn it reports: neither is a row.
            SessionRecord::Notice(notice) if notice.kind == NoticeKind::System => {
                self.push_row(TranscriptRow::System {
                    content: notice.text.clone(),
                });
            }
            // The completion turn's trigger row is the record it carries, never
            // the prompt text the turn ran: the row occupies the turn's user
            // position and holds the peer task's own identity.
            SessionRecord::A2aTask(task) => {
                self.push_row(TranscriptRow::User {
                    content: task.task.id.clone(),
                    stamp: None,
                });
            }
            SessionRecord::Turn(_) => self.turn_seq += 1,
            SessionRecord::Compaction(_)
            | SessionRecord::Notice(_)
            | SessionRecord::Permission(_)
            | SessionRecord::Session(_) => {}
        }
    }

    /// Folds one inference record: a call's framing draws nothing, its answer
    /// text and its settled reasoning are one row each.
    fn push_inference(&mut self, record: &InferenceRecord) {
        match record {
            InferenceRecord::Chunk {
                inference,
                aggregated,
                ..
            } => self.upsert(
                Block::Answer(*inference),
                TranscriptRow::Assistant {
                    content: aggregated.clone(),
                },
            ),
            InferenceRecord::ReasoningSettled {
                inference,
                thinking,
                redacted,
                ..
            } => self.upsert(
                Block::Reasoning(*inference),
                TranscriptRow::Reasoning {
                    // A withheld block carries no text: the row keeps the flag, and
                    // the drawer shows the placeholder.
                    text: thinking.clone().unwrap_or_default(),
                    redacted: *redacted,
                },
            ),
            InferenceRecord::Started { .. }
            | InferenceRecord::ReasoningChunk { .. }
            | InferenceRecord::Completed { .. }
            | InferenceRecord::Stopped { .. } => {}
        }
    }

    /// Folds one tool record: the call and its completion are the one row the call
    /// is, written where the call is.
    fn push_tool(&mut self, record: &ToolRecord) {
        match record {
            ToolRecord::Started { call } => {
                let index = self.push_row(TranscriptRow::Tool {
                    call_id: call.id().as_str().to_owned(),
                    name: call.name.0.clone(),
                    executed_name: None,
                    arguments: Some(call.arguments.clone()),
                    result: None,
                    success: None,
                    status: None,
                    error_kind: None,
                });
                self.calls.insert(call.id().as_str().to_owned(), index);
            }
            ToolRecord::Completed { call, outcome, .. } => {
                let row = TranscriptRow::from_tool(call, outcome);
                match self.calls.get(call.id().as_str()).copied() {
                    Some(index) => self.replace(index, row),
                    None => {
                        let index = self.push_row(row);
                        self.calls.insert(call.id().as_str().to_owned(), index);
                    }
                }
            }
        }
    }

    /// Writes `row` into the block `block` already holds, or opens the block at the
    /// fold's next position.
    fn upsert(&mut self, block: Block, row: TranscriptRow) {
        match self.blocks.get(&block).copied() {
            Some(index) => self.replace(index, row),
            None => {
                let index = self.push_row(row);
                self.blocks.insert(block, index);
            }
        }
    }

    /// Appends `row` at the fold's next position, bound to the turn it was
    /// published under, and answers the position it took.
    fn push_row(&mut self, row: TranscriptRow) -> usize {
        let row_seq = self.records.len() as i64;
        self.records.push(
            TranscriptRecord::new(self.session_id.as_str(), row_seq, row)
                .with_turn_seq(Some(self.turn_seq)),
        );
        self.records.len() - 1
    }

    /// Rewrites the row at `index`, keeping the position and the turn the block
    /// was opened under.
    fn replace(&mut self, index: usize, row: TranscriptRow) {
        let turn_seq = self.records[index].turn_seq();
        self.records[index] = TranscriptRecord::new(self.session_id.as_str(), index as i64, row)
            .with_turn_seq(turn_seq);
    }
}

// endregion: --- Fold

// region:    --- TranscriptRow

impl TranscriptRow {
    /// The row one prompt is: the text the session accepted, and the footer facts
    /// its stamps recorded.
    ///
    /// A stamp exists only for an instant that can stand behind a footer, so an
    /// identity with no instant folds to no stamp rather than to a row the store
    /// could not write.
    ///
    /// The constructor sits beside the fold, not beside the row: the persisted
    /// shape names no kernel symbol, and the fold is the one place that reads the
    /// record vocabulary these take.
    fn from_prompt(prompt: &PromptRecord) -> Self {
        let stamp = prompt.stamps.millis.map(|millis| TranscriptStamp {
            millis,
            model: prompt.stamps.model.clone(),
            agent: prompt.stamps.agent.clone(),
        });
        Self::User {
            content: prompt.text.clone(),
            stamp,
        }
    }

    /// The row one settled call is: the call as the model asked it, and the
    /// outcome the completion carried.
    ///
    /// The call's identity is the record's: the kernel derives it from the name
    /// and the arguments, so a stored row and a replayed one name the same call. A
    /// call that produced no result carries no result and no verdict — the row
    /// states the disposition alone.
    ///
    /// The failure's classification rides the row in the wire name the outcome
    /// states, so a reload replays the kind the call settled with instead of the
    /// fallback. The sentence does not: no record column keeps the producer's own
    /// message, and the replayed sentence is the result text the row carries —
    /// the rule the store's other replay path already takes.
    fn from_tool(call: &ToolCall, outcome: &ToolOutcome) -> Self {
        let (executed_name, result, success) = match outcome {
            ToolOutcome::Success { text } => {
                (Some(call.name.0.clone()), Some(text.clone()), Some(true))
            }
            ToolOutcome::Failed { text, .. } => {
                (Some(call.name.0.clone()), Some(text.clone()), Some(false))
            }
            ToolOutcome::Cancelled { .. } => (None, None, None),
        };
        Self::Tool {
            call_id: call.id().as_str().to_owned(),
            name: call.name.0.clone(),
            executed_name,
            arguments: Some(call.arguments.clone()),
            result,
            success,
            status: Some(ToolCallStatus::from(outcome.status())),
            error_kind: outcome.error().map(|error| error.kind.as_str().to_owned()),
        }
    }
}

// endregion: --- TranscriptRow

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/transcript/fold/carriers.rs"]
mod carriers_test;

#[cfg(test)]
#[path = "../../test/transcript/fold/inference.rs"]
mod inference_test;

#[cfg(test)]
#[path = "../../test/transcript/fold/lines.rs"]
mod lines_test;

#[cfg(test)]
#[path = "../../test/transcript/fold/order.rs"]
mod order_test;

#[cfg(test)]
#[path = "../../test/transcript/fold/prompt.rs"]
mod prompt_test;

#[cfg(test)]
#[path = "../../test/transcript/fold/support.rs"]
mod support;

#[cfg(test)]
#[path = "../../test/transcript/fold/tool.rs"]
mod tool_test;

#[cfg(test)]
#[path = "../../test/transcript/fold/turns.rs"]
mod turns_test;

// endregion: --- Tests

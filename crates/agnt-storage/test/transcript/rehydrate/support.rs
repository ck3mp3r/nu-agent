//! The fixture transcript every rehydration test projects: the session, the
//! rows that carry its turns, and the log that folds to them.

use super::*;

use agnt_kernel::{
    A2aTaskRecord, CompactionSource, ErrorRecord, ExternalTaskRecord, ExternalTaskState,
    ExternalTaskStatus, PromptRecord, PromptStamps, ToolErrorKind, ToolOutcome,
};

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The session every fixture folds under.
pub(super) const SESSION: &str = "session-rehydrate";

/// The row at `row_seq` of the fixture session, bound to the first turn.
pub(super) fn record(row_seq: i64, row: TranscriptRow) -> TranscriptRecord {
    TranscriptRecord::new(SESSION, row_seq, row).with_turn_seq(Some(1))
}

/// Every record the log carries, named by variant, in order.
pub(super) fn log_kinds(log: &[SessionRecord]) -> Vec<&'static str> {
    log.iter()
        .map(|record| match record {
            SessionRecord::Inference(InferenceRecord::Started { .. }) => "started",
            SessionRecord::Inference(InferenceRecord::Chunk { .. }) => "chunk",
            SessionRecord::Inference(InferenceRecord::ReasoningSettled { .. }) => "reasoning",
            SessionRecord::Inference(InferenceRecord::Completed { .. }) => "completed",
            SessionRecord::Inference(_) => "inference",
            SessionRecord::Prompt(_) => "prompt",
            SessionRecord::Tool(ToolRecord::Started { .. }) => "tool_started",
            SessionRecord::Tool(ToolRecord::Completed { .. }) => "tool_completed",
            SessionRecord::Compaction(_) => "compaction",
            SessionRecord::Notice(_) => "notice",
            SessionRecord::A2aTask(_) => "a2a",
            SessionRecord::Permission(_) => "gate",
            SessionRecord::Turn(_) => "turn",
            SessionRecord::Session(_) => "session",
        })
        .collect()
}

/// The delta text each answer block carries, in order.
pub(super) fn deltas(log: &[SessionRecord]) -> Vec<&str> {
    log.iter()
        .filter_map(|record| match record {
            SessionRecord::Inference(InferenceRecord::Chunk { delta, .. }) => Some(delta.as_str()),
            _ => None,
        })
        .collect()
}

/// The reasoning blocks the log settles: the text and the flag of each.
pub(super) fn reasons(log: &[SessionRecord]) -> Vec<(Option<&str>, bool)> {
    log.iter()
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

/// The calls the log dispatches, in order.
pub(super) fn started_calls(log: &[SessionRecord]) -> Vec<&ToolCall> {
    log.iter()
        .filter_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Started { call }) => Some(call),
            _ => None,
        })
        .collect()
}

/// The completion outcomes the log carries, in order.
pub(super) fn outcomes(log: &[SessionRecord]) -> Vec<&ToolOutcome> {
    log.iter()
        .filter_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Completed { outcome, .. }) => Some(outcome),
            _ => None,
        })
        .collect()
}

/// The compaction summaries the log carries, in order.
pub(super) fn summaries(log: &[SessionRecord]) -> Vec<&str> {
    log.iter()
        .filter_map(|record| match record {
            SessionRecord::Compaction(CompactionRecord::Completed { summary, .. }) => {
                Some(summary.as_str())
            }
            _ => None,
        })
        .collect()
}

/// The log one session publishes: every block kind a row carries, a completion
/// turn, and the boundaries that place them.
pub(super) fn every_block_log() -> Result<Vec<SessionRecord>> {
    let answer = InferenceId::mint();
    let thinking = InferenceId::mint();
    let read = ToolCall::new(
        "read".to_owned(),
        ToolSource::Unknown,
        "{\"path\":\"a.txt\"}".to_owned(),
    );
    let nu = ToolCall::new(
        "nu".to_owned(),
        ToolSource::Unknown,
        "{\"command\":\"ls\"}".to_owned(),
    );
    let ping = ToolCall::new(
        "nu".to_owned(),
        ToolSource::Unknown,
        "{\"command\":\"ping\"}".to_owned(),
    );
    let turn = || SessionRecord::Turn(TurnRecord::Completed { duration_ms: 5 });
    Ok(vec![
        SessionRecord::Prompt(PromptRecord {
            text: "q1".to_owned(),
            stamps: PromptStamps {
                millis: Some(1_790_974_800_213),
                model: Some("anthropic/claude-sonnet-4-5".to_owned()),
                agent: Some("architect".to_owned()),
            },
            task_id: None,
        }),
        SessionRecord::Inference(InferenceRecord::Started { inference: answer }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference: answer,
            delta: "a1".to_owned(),
            aggregated: "a1".to_owned(),
        }),
        SessionRecord::Inference(InferenceRecord::Started {
            inference: thinking,
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: thinking,
            thinking: Some("why".to_owned()),
            redacted: false,
            elapsed_millis: None,
        }),
        SessionRecord::Tool(ToolRecord::Started { call: read.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call: read,
            outcome: ToolOutcome::Success {
                text: "the file's text".to_owned(),
            },
            elapsed_millis: None,
        }),
        SessionRecord::Tool(ToolRecord::Started { call: nu.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call: nu,
            outcome: ToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord::new(ToolErrorKind::Cancelled, ""),
            },
            elapsed_millis: None,
        }),
        // A classified failure: the row keeps the kind, so the projection back
        // replays the call with it.
        SessionRecord::Tool(ToolRecord::Started { call: ping.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call: ping,
            outcome: ToolOutcome::Failed {
                text: "it timed out".to_owned(),
                error: ErrorRecord::new(ToolErrorKind::Timeout, "it timed out"),
            },
            elapsed_millis: None,
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::System,
            text: "a note".to_owned(),
        }),
        turn(),
        SessionRecord::A2aTask(task_record()?),
        turn(),
        SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(CompactionSource::Auto),
            summary: "rolled up".to_owned(),
        }),
        turn(),
    ])
}

/// A peer task that reached a terminal state.
pub(super) fn task_record() -> Result<A2aTaskRecord> {
    Ok(A2aTaskRecord {
        task: ExternalTaskRecord {
            id: "afa1fbf3-1111-2222-3333-444444444444".to_owned(),
            context_id: None,
            parent_task_id: None,
            status: ExternalTaskStatus {
                state: ExternalTaskState::Rejected,
                timestamp: chrono::DateTime::from_timestamp(1_700_000_000, 0)
                    .ok_or("valid timestamp")?,
                message: None,
            },
            history: None,
            artifacts: Vec::new(),
            created_at: None,
            metadata: None,
        },
        agent_label: "lucy".to_owned(),
    })
}

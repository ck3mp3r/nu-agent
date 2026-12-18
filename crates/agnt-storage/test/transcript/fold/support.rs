//! The fixtures every fold test builds its log from: the session the log folds
//! under, and the records its rows are built from.

use super::*;

use agnt_kernel::{
    A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus, PromptRecord,
    PromptStamps, Usage,
};

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The session every fixture folds under.
pub(super) const SESSION: &str = "session-fold";

/// The row at `row_seq` of the fixture session, bound to the first turn.
pub(super) fn record(row_seq: i64, row: TranscriptRow) -> TranscriptRecord {
    TranscriptRecord::new(SESSION, row_seq, row).with_turn_seq(Some(1))
}

/// A prompt carrying no footer facts.
pub(super) fn prompt(text: &str) -> PromptRecord {
    PromptRecord {
        text: text.to_owned(),
        stamps: PromptStamps::default(),
        task_id: None,
    }
}

/// The totals a replayed call reports: none.
pub(super) fn usage() -> Usage {
    Usage {
        input_tokens: 0,
        output_tokens: 0,
        total_tokens: None,
        reasoning_tokens: None,
        cost: None,
        cost_complete: false,
    }
}

/// A peer task that reached a terminal state.
pub(super) fn task_record() -> Result<A2aTaskRecord> {
    let timestamp = chrono::DateTime::from_timestamp(1_700_000_000, 0).ok_or("valid timestamp")?;
    Ok(A2aTaskRecord {
        task: ExternalTaskRecord {
            id: "afa1fbf3-1111-2222-3333-444444444444".to_owned(),
            context_id: None,
            parent_task_id: None,
            status: ExternalTaskStatus {
                state: ExternalTaskState::Rejected,
                timestamp,
                message: None,
            },
            history: None,
            artifacts: Vec::new(),
            created_at: Some(timestamp),
            metadata: None,
        },
        agent_label: "lucy".to_owned(),
    })
}

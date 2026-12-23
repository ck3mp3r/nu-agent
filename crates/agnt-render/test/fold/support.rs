//! The fixtures the fold's cases share: a list the fold writes into, the door a
//! surface hands it, and the records each case folds.

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::fold::{Door, NoDoor, StreamCursor, TranscriptFold, TranscriptList};
use agnt_kernel::{
    A2aTaskRecord, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus, InferenceId,
    InferenceRecord, PermissionRecord, PromptRecord, PromptStamps, RequestId, SessionRecord,
    ToolCall,
};

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A list the fold writes into: the entries, the fold ordinal, and the three
/// streaming boundaries, exactly what a surface supplies.
#[derive(Debug, Default)]
pub(super) struct TestList {
    pub(super) entries: Vec<TranscriptEntry>,
    pub(super) applied: usize,
    /// How many claims this list refuses: a surface whose ordinal already holds
    /// the record.
    pub(super) refuse: usize,
    pub(super) answer: StreamCursor,
    pub(super) reasoning: StreamCursor,
    pub(super) summary_start: Option<usize>,
}

impl TranscriptList for TestList {
    fn claim(&mut self) -> bool {
        if self.refuse > 0 {
            self.refuse -= 1;
            return false;
        }
        self.applied += 1;
        true
    }

    fn entries_len(&self) -> usize {
        self.entries.len()
    }

    fn entry(&self, index: usize) -> Option<&TranscriptEntry> {
        self.entries.get(index)
    }

    fn entry_mut(&mut self, index: usize) -> Option<&mut TranscriptEntry> {
        self.entries.get_mut(index)
    }

    fn append(&mut self, entry: TranscriptEntry) -> usize {
        self.entries.push(entry);
        self.entries.len() - 1
    }

    fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
    }

    fn answer(&self) -> StreamCursor {
        self.answer
    }

    fn set_answer(&mut self, cursor: StreamCursor) {
        self.answer = cursor;
    }

    fn reasoning(&self) -> StreamCursor {
        self.reasoning
    }

    fn set_reasoning(&mut self, cursor: StreamCursor) {
        self.reasoning = cursor;
    }

    fn summary_start(&self) -> Option<usize> {
        self.summary_start
    }

    fn set_summary_start(&mut self, start: Option<usize>) {
        self.summary_start = start;
    }
}

/// The door a surface with a derivation of its own hands the fold.
pub(super) struct TestDoor<'a>(pub(super) &'a str);

impl Door for TestDoor<'_> {
    fn door_card(&self, _call: &ToolCall) -> Option<String> {
        Some(self.0.to_string())
    }
}

/// The call every tool fixture uses: a `nu` command whose card is its arguments.
pub(super) fn nu_call() -> ToolCall {
    ToolCall::new(
        "nu",
        agnt_kernel::ToolSource::Builtin,
        r#"{"command":"ls"}"#,
    )
}

pub(super) fn prompt(text: &str) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.to_string(),
        stamps: PromptStamps {
            millis: Some(7),
            model: Some("m".to_string()),
            agent: Some("a".to_string()),
        },
        task_id: None,
    })
}

pub(super) fn chunk(inference: InferenceId, text: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Chunk {
        inference,
        delta: text.to_string(),
        aggregated: text.to_string(),
    })
}

pub(super) fn a2a_completion() -> SessionRecord {
    SessionRecord::A2aTask(A2aTaskRecord {
        task: ExternalTaskRecord {
            id: "task-0001".to_string(),
            context_id: None,
            parent_task_id: None,
            status: ExternalTaskStatus {
                state: ExternalTaskState::Completed,
                timestamp: chrono::Utc::now(),
                message: None,
            },
            history: None,
            artifacts: Vec::new(),
            created_at: None,
            metadata: None,
        },
        agent_label: "peer".to_string(),
    })
}

pub(super) fn beat(call: ToolCall, shows_preview: bool, preview: Option<&str>) -> SessionRecord {
    SessionRecord::Permission(PermissionRecord::Requested {
        request_id: RequestId::mint(),
        call,
        rule_identity: "tool:nu".to_string(),
        scope: "tool".to_string(),
        target_field: None,
        pattern: "nu".to_string(),
        mode: Some("apply".to_string()),
        summary: "nu".to_string(),
        shows_preview,
        preview: preview.map(str::to_string),
    })
}

pub(super) fn fold_records(records: &[SessionRecord]) -> (TranscriptFold, TestList) {
    let mut fold = TranscriptFold::default();
    let mut list = TestList::default();
    for record in records {
        fold.apply(&mut list, record, &NoDoor, Some(1_000));
    }
    (fold, list)
}

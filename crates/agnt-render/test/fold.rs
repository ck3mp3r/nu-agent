//! The record → entry mapping, over real kernel records.
//!
//! Every test folds a record sequence into a [`TestList`] and asserts the entry
//! list both surfaces now share.

use crate::transcript::entry::{TaskEntry, TranscriptEntry};
use crate::transcript::fold::{Door, NoDoor, StreamCursor, TranscriptFold, TranscriptList};
use crate::transcript::ir::MessageRole;
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{
    A2aTaskRecord, AutoResolution, CompactionRecord, CompactionSource, ExternalTaskRecord,
    ExternalTaskState, ExternalTaskStatus, InferenceId, InferenceRecord, NoticeKind, NoticeRecord,
    PermissionRecord, PromptRecord, PromptStamps, RequestId, SessionRecord, StopCause,
    SummaryStage, ToolCall, ToolOutcome, ToolRecord, TurnRecord,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A list the fold writes into: the entries, the fold ordinal, and the three
/// streaming boundaries, exactly what a surface supplies.
#[derive(Debug, Default)]
struct TestList {
    entries: Vec<TranscriptEntry>,
    applied: usize,
    /// How many claims this list refuses: a surface whose ordinal already holds
    /// the record.
    refuse: usize,
    answer: StreamCursor,
    reasoning: StreamCursor,
    summary_start: Option<usize>,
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
struct TestDoor<'a>(&'a str);

impl Door for TestDoor<'_> {
    fn door_card(&self, _call: &ToolCall) -> Option<String> {
        Some(self.0.to_string())
    }
}

/// The call every tool fixture uses: a `nu` command whose card is its arguments.
fn nu_call() -> ToolCall {
    ToolCall::new(
        "nu",
        agnt_kernel::ToolSource::Builtin,
        r#"{"command":"ls"}"#,
    )
}

fn prompt(text: &str) -> SessionRecord {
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

fn chunk(inference: InferenceId, text: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Chunk {
        inference,
        delta: text.to_string(),
        aggregated: text.to_string(),
    })
}

fn a2a_completion() -> SessionRecord {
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

fn beat(call: ToolCall, shows_preview: bool, preview: Option<&str>) -> SessionRecord {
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

fn fold_records(records: &[SessionRecord]) -> (TranscriptFold, TestList) {
    let mut fold = TranscriptFold::default();
    let mut list = TestList::default();
    for record in records {
        fold.apply(&mut list, record, &NoDoor, Some(1_000));
    }
    (fold, list)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a prompt folds, THEN the list SHALL hold one user row carrying the
/// record's stamps verbatim.
#[test]
fn test_fold_prompt_is_one_user_row_with_its_stamps() -> Result<()> {
    // -- Exec
    let (_fold, list) = fold_records(&[prompt("hello")]);

    // -- Check
    let [TranscriptEntry::Message(message)] = list.entries.as_slice() else {
        return Err("one message entry".into());
    };
    assert_eq!(message.role, MessageRole::User);
    assert_eq!(message.markdown, "hello");
    assert_eq!(message.timestamp_millis, Some(7));
    assert_eq!(message.model.as_deref(), Some("m"));
    assert_eq!(message.agent.as_deref(), Some("a"));
    Ok(())
}

/// WHEN a peer task reaches a terminal state, THEN the list SHALL hold one user
/// row whose stamp is the instant the surface folded it.
#[test]
fn test_fold_a2a_completion_is_one_user_row_stamped_by_the_surface() -> Result<()> {
    // -- Exec
    let (_fold, list) = fold_records(&[a2a_completion()]);

    // -- Check
    let [TranscriptEntry::Message(message)] = list.entries.as_slice() else {
        return Err("one message entry".into());
    };
    assert_eq!(message.role, MessageRole::User);
    assert!(
        message.markdown.contains("COMPLETED"),
        "{}",
        message.markdown
    );
    assert_eq!(message.timestamp_millis, Some(1_000));
    Ok(())
}

/// WHEN a call streams two deltas, THEN the list SHALL hold one block holding the
/// last aggregate, and its boundary SHALL extend its last row alone.
#[test]
fn test_fold_answer_block_is_one_entry_a_burst_rewrites() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let records = [chunk(inference, "a"), chunk(inference, "a b")];

    // -- Exec
    let (fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Message(message)] = list.entries.as_slice() else {
        return Err("one message entry".into());
    };
    assert_eq!(message.markdown, "a b");
    assert_eq!(fold.frontier(), Some(0));
    assert!(fold.streams_last_row(&list, 0));
    Ok(())
}

/// WHEN a reasoning settle lands on the rail a chunk opened, THEN the rail SHALL
/// morph in place: one entry, `Done`, carrying the settled text.
#[test]
fn test_fold_reasoning_settle_morphs_the_open_rail() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let records = [
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference,
            delta: "think".to_string(),
            aggregated: "think".to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference,
            thinking: Some("think".to_string()),
            redacted: false,
            elapsed_millis: Some(5),
        }),
    ];

    // -- Exec
    let (fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Reasoning(rail)] = list.entries.as_slice() else {
        return Err("one rail entry".into());
    };
    assert_eq!(rail.status, ItemStatus::Done);
    assert_eq!(rail.thinking.as_deref(), Some("think"));
    assert_eq!(rail.elapsed_millis, Some(5));
    assert_eq!(fold.frontier(), None);
    Ok(())
}

/// WHEN a settle names a call that streamed no delta, THEN the settled rail SHALL
/// be pushed: a withheld block has no rail to morph.
#[test]
fn test_fold_redacted_settle_pushes_the_rail() -> Result<()> {
    // -- Setup & Fixtures
    let records = [SessionRecord::Inference(
        InferenceRecord::ReasoningSettled {
            inference: InferenceId::mint(),
            thinking: None,
            redacted: true,
            elapsed_millis: None,
        },
    )];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Reasoning(rail)] = list.entries.as_slice() else {
        return Err("one rail entry".into());
    };
    assert!(rail.redacted);
    Ok(())
}

/// WHEN a call starts and settles, THEN the list SHALL hold exactly one tool
/// entry, settled in place with its disposition, body, and measure.
#[test]
fn test_fold_tool_call_is_one_entry_for_its_whole_life() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let records = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call: call.clone(),
            outcome: ToolOutcome::Success {
                text: "done".to_string(),
            },
            elapsed_millis: Some(9),
        }),
    ];

    // -- Exec
    let (fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done);
    assert_eq!(tool.elapsed_millis, Some(9));
    assert_eq!(fold.frontier(), None);
    Ok(())
}

/// WHEN the gate's beat lands on a started call, THEN its content SHALL form the
/// card on that call's own entry.
#[test]
fn test_fold_gate_beat_lands_the_card_on_the_call() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let records = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        beat(call, true, Some("ls | sort")),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(tool.preview.is_some(), "the beat's content is the card");
    Ok(())
}

/// WHEN a card arrives before its call, THEN it SHALL be held and land when the
/// call's own `Started` record folds.
#[test]
fn test_fold_card_before_its_call_lands_when_the_call_starts() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let held = beat(call.clone(), true, Some("ls | sort"));
    let started = SessionRecord::Tool(ToolRecord::Started { call });

    // -- Exec
    let (_fold, list) = fold_records(&[held, started]);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(tool.preview.is_some(), "the held card lands on the call");
    Ok(())
}

/// WHEN a call starts with no beat, THEN the door SHALL card it; and WHEN a beat
/// then answers none, THEN the door's card SHALL be cleared.
#[test]
fn test_fold_door_cards_a_call_and_a_beat_clears_it() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let mut fold = TranscriptFold::default();
    let mut list = TestList::default();
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });

    // -- Exec
    fold.apply(&mut list, &started, &TestDoor("ls | sort"), None);
    let door_carded = matches!(
        list.entries.as_slice(),
        [TranscriptEntry::Tool(tool)] if tool.preview.is_some()
    );
    fold.apply(
        &mut list,
        &beat(call, false, None),
        &TestDoor("ls | sort"),
        None,
    );

    // -- Check
    assert!(door_carded, "the door cards a call no beat answered");
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(
        tool.preview.is_none(),
        "the beat's absence outranks the door"
    );
    Ok(())
}

/// WHEN a policy allowed a call with content, THEN that content SHALL form the
/// card on the call's own entry.
#[test]
fn test_fold_auto_resolved_allow_lands_the_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let records = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Permission(PermissionRecord::AutoResolved {
            rule_identity: "tool:nu".to_string(),
            action: AutoResolution::Allow,
            reason: None,
            call_id: Some(call.id().clone()),
            shows_preview: true,
            preview: Some("ls | sort".to_string()),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(tool.preview.is_some());
    Ok(())
}

/// WHEN a notice record folds, THEN its kind SHALL decide the row: a system line
/// as written, a turn error with the fold's prefix, and a warning no row at all.
#[test]
fn test_fold_notice_kinds_decide_the_row() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::System,
            text: "system".to_string(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::TurnError,
            text: "boom".to_string(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::Warning,
            text: "warned".to_string(),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let texts: Vec<&str> = list
        .entries
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Notice(notice) => Some(notice.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["system", "Error: boom"]);
    Ok(())
}

/// WHEN a compaction streams and then completes, THEN its two rows SHALL be the
/// call line and the canonical summary, and the streamed block SHALL be gone.
#[test]
fn test_fold_compaction_streams_then_replaces_its_summary() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        SessionRecord::Compaction(CompactionRecord::Started {
            source: CompactionSource::Auto,
        }),
        SessionRecord::Compaction(CompactionRecord::SummaryChunk {
            source: CompactionSource::Auto,
            stage: SummaryStage::History,
            delta: "part".to_string(),
            aggregated: "part".to_string(),
        }),
        SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(CompactionSource::Auto),
            summary: "the swept context".to_string(),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [
        TranscriptEntry::Task(task),
        TranscriptEntry::Message(message),
    ] = list.entries.as_slice()
    else {
        return Err("the call line and the canonical summary".into());
    };
    let TaskEntry {
        name,
        summary,
        status,
    } = task;
    assert_eq!(name, "Compaction");
    assert_eq!(summary, "auto");
    assert_eq!(*status, ItemStatus::Done);
    assert_eq!(message.markdown, "the swept context");
    Ok(())
}

/// WHEN a call stopped before it settled, THEN its rail SHALL close as
/// `Cancelled`, and a user cancel SHALL add no row.
#[test]
fn test_fold_stopped_call_closes_the_rail_without_a_cancel_row() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let records = [
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference,
            delta: "think".to_string(),
            aggregated: "think".to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Stopped {
            cause: StopCause::UserCancelled,
            reason: "stopped".to_string(),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Reasoning(rail)] = list.entries.as_slice() else {
        return Err("the rail alone".into());
    };
    assert_eq!(rail.status, ItemStatus::Cancelled);
    Ok(())
}

/// WHEN the list already holds the record, THEN the fold SHALL write nothing.
#[test]
fn test_fold_unclaimed_record_writes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut fold = TranscriptFold::default();
    let mut list = TestList {
        refuse: 1,
        ..TestList::default()
    };

    // -- Exec
    let report = fold.apply(&mut list, &prompt("hello"), &NoDoor, None);

    // -- Check
    assert!(!report.changed);
    assert!(list.entries.is_empty());
    Ok(())
}

/// WHEN a session or turn boundary folds, THEN it SHALL write no row: those are
/// the surface's bookkeeping.
#[test]
fn test_fold_turn_boundary_writes_no_row() -> Result<()> {
    // -- Exec
    let (_fold, list) = fold_records(&[SessionRecord::Turn(TurnRecord::Completed {
        duration_ms: 1,
    })]);

    // -- Check
    assert!(list.entries.is_empty());
    Ok(())
}

// endregion: --- Tests

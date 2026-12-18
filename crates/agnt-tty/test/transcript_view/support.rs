//! Fixtures for the TTY transcript view suite: one record per fact the fold
//! knows, so a test names the record family it folds instead of building it.

use crate::transcript_view::TranscriptFold;
use agnt_kernel::{
    AutoResolution, CompactionRecord, CompactionSource, ErrorRecord, InferenceId, InferenceRecord,
    NoticeKind, NoticeRecord, PermissionRecord, PromptRecord, PromptStamps, RequestId, SessionId,
    SessionLifecycle, SessionRecord, StopCause, SummaryStage, ToolCall, ToolCallId, ToolErrorKind,
    ToolOutcome, ToolRecord, ToolSource, TurnRecord, Usage,
};

/// The policy a TTY transcript paints at: no suppression, the full content.
pub(crate) fn policy() -> crate::policy::UiPolicy {
    crate::policy::UiPolicy {
        quiet: false,
        verbosity: crate::policy::Verbosity::Normal,
        tier: crate::policy::ContentTier::Bodies,
    }
}

/// The stamps one prompt carries in these fixtures.
pub(crate) fn stamps() -> PromptStamps {
    PromptStamps {
        millis: Some(1_700_000_000_000),
        model: Some("openai/gpt-5".to_string()),
        agent: Some("default".to_string()),
    }
}

/// A prompt the session accepted.
pub(crate) fn prompt(text: &str) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.to_string(),
        stamps: stamps(),
        task_id: None,
    })
}

/// One completion call's identity.
pub(crate) fn inference() -> InferenceId {
    InferenceId::mint()
}

pub(crate) fn inference_started(inference: InferenceId) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started { inference })
}

pub(crate) fn inference_chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Chunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

pub(crate) fn inference_completed() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 12,
            output_tokens: 8,
            total_tokens: Some(20),
            reasoning_tokens: None,
            cost: None,
            cost_complete: false,
        },
    })
}

pub(crate) fn reasoning_chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningChunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

pub(crate) fn reasoning_settled(
    inference: InferenceId,
    thinking: Option<&str>,
    redacted: bool,
    elapsed_millis: Option<u64>,
) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference,
        thinking: thinking.map(str::to_string),
        redacted,
        elapsed_millis,
    })
}

pub(crate) fn stopped(cause: StopCause, reason: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Stopped {
        cause,
        reason: reason.to_string(),
    })
}

/// An `edit` call on `path`: the tailored line, and the tool whose result is a diff.
pub(crate) fn edit_call_at(path: &str) -> ToolCall {
    ToolCall::new(
        "edit",
        ToolSource::Builtin,
        format!(r#"{{"path":"{path}"}}"#),
    )
}

/// An `edit` call on the render module.
pub(crate) fn edit_call() -> ToolCall {
    edit_call_at("src/render.rs")
}

/// A `read` call: a tailored line with no result body.
pub(crate) fn read_call() -> ToolCall {
    ToolCall::new("read", ToolSource::Builtin, r#"{"path":"src/plan.rs"}"#)
}

/// A `nu` call: the card the gate draws for it is the command it names.
pub(crate) fn nu_call(command: &str) -> ToolCall {
    ToolCall::new(
        "nu",
        ToolSource::Builtin,
        format!(r#"{{"command":"{command}"}}"#),
    )
}

/// A plugin tool: an open-set call, so its rail is the name alone when the
/// entry carries content.
pub(crate) fn plugin_call() -> ToolCall {
    ToolCall::new("lookup", ToolSource::Mcp, r#"{"query":"render loop"}"#)
}

pub(crate) fn tool_started(call: &ToolCall) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started { call: call.clone() })
}

pub(crate) fn tool_completed(
    call: &ToolCall,
    outcome: ToolOutcome,
    elapsed_millis: Option<u64>,
) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call: call.clone(),
        outcome,
        elapsed_millis,
    })
}

pub(crate) fn succeeded(text: &str) -> ToolOutcome {
    ToolOutcome::Success {
        text: text.to_string(),
    }
}

pub(crate) fn failed(text: &str) -> ToolOutcome {
    ToolOutcome::Failed {
        text: text.to_string(),
        error: ErrorRecord::new(ToolErrorKind::Other, "the tool failed"),
    }
}

pub(crate) fn permission_requested(
    call: &ToolCall,
    shows_preview: bool,
    preview: Option<&str>,
) -> SessionRecord {
    SessionRecord::Permission(PermissionRecord::Requested {
        request_id: RequestId::mint(),
        call: call.clone(),
        rule_identity: "tool:edit".to_string(),
        scope: "global".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview,
        preview: preview.map(str::to_string),
    })
}

pub(crate) fn auto_resolved(
    action: AutoResolution,
    call_id: Option<&ToolCallId>,
    shows_preview: bool,
    preview: Option<&str>,
) -> SessionRecord {
    SessionRecord::Permission(PermissionRecord::AutoResolved {
        rule_identity: "tool:edit".to_string(),
        action,
        reason: None,
        call_id: call_id.cloned(),
        shows_preview,
        preview: preview.map(str::to_string),
    })
}

pub(crate) fn notice(kind: NoticeKind, text: &str) -> SessionRecord {
    SessionRecord::Notice(NoticeRecord {
        kind,
        text: text.to_string(),
    })
}

pub(crate) fn session_started() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Started {
        session_id: SessionId::new("session-1"),
        hydrated: false,
    })
}

pub(crate) fn turn_completed() -> SessionRecord {
    SessionRecord::Turn(TurnRecord::Completed { duration_ms: 42 })
}

pub(crate) fn compaction_started(source: CompactionSource) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Started { source })
}

pub(crate) fn summary_chunk(
    source: CompactionSource,
    stage: SummaryStage,
    aggregated: &str,
) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::SummaryChunk {
        source,
        stage,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

pub(crate) fn compaction_completed(
    source: Option<CompactionSource>,
    summary: &str,
) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Completed {
        source,
        summary: summary.to_string(),
    })
}

pub(crate) fn compaction_failed(source: CompactionSource, message: &str) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Failed {
        source,
        message: message.to_string(),
    })
}

pub(crate) fn uncompacted(source: CompactionSource) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Uncompacted { source })
}

// region:    --- Turn fixture

/// One turn's records: a prompt, a rail, a settled read, an edit with its diff,
/// a compaction that replaced a streamed block, and a system notice.
pub(crate) fn turn_records() -> Vec<SessionRecord> {
    let call_of_rail = inference();
    let read = read_call();
    let edit = edit_call();
    let diff = "--- a/src/render.rs\n+++ b/src/render.rs\n@@ -1 +1 @@\n-old\n+new\n";
    vec![
        session_started(),
        prompt("what changed in the render loop?"),
        reasoning_chunk(call_of_rail, "weighing the seams"),
        reasoning_settled(call_of_rail, Some("the seams settled"), false, Some(1_200)),
        tool_started(&read),
        tool_completed(&read, succeeded("file contents"), Some(12)),
        tool_started(&edit),
        tool_completed(&edit, succeeded(diff), Some(40)),
        compaction_started(CompactionSource::Auto),
        summary_chunk(CompactionSource::Auto, SummaryStage::History, "a sweep"),
        compaction_completed(Some(CompactionSource::Auto), "the swept context"),
        notice(NoticeKind::System, "the session is recorded"),
        turn_completed(),
    ]
}

// endregion: --- Turn fixture

/// Fold `records` in arrival order.
pub(crate) fn fold_records(records: &[SessionRecord]) -> TranscriptFold {
    let mut fold = TranscriptFold::default();
    for record in records {
        fold.fold(record);
    }
    fold
}

/// Fold `records` in arrival order, with the working directory the mode hands the
/// surface: the base a call's own card resolves against.
pub(crate) fn fold_records_in(cwd: &std::path::Path, records: &[SessionRecord]) -> TranscriptFold {
    let mut fold = TranscriptFold::default().with_cwd(cwd);
    for record in records {
        fold.fold(record);
    }
    fold
}

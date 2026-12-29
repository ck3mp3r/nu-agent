//! Shared fixtures for the transcript test modules.
//!
//! Holds the imports and the helpers every topical transcript test file needs.
//! Sub-files pull them in with `use super::*;`.

pub(super) use crate::state::{AppState, ToolCallLine, ToolCallStatus};
pub(super) use agnt_render::transcript::entry::{
    MessageEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
pub(super) use agnt_render::transcript::fold::TranscriptList;
pub(super) use agnt_render::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, ToolName,
};
pub(super) use agnt_render::transcript::renderer::ItemStatus;
pub(super) use agnt_runtime::protocol::events::{ToolCall, ToolOutcome};

pub(super) use crate::rendering::theme::TuiTheme;
pub(super) use crate::test_support::{
    reload_log, reloaded_prompt, reloaded_tool, reloaded_turn_end,
};
pub(super) use agnt_runtime::protocol::events::InferenceId;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The content-block cap defined in production code. Tests reference this to
/// avoid magic numbers.
pub(super) const MAX_TRANSCRIPT_ENTRIES: usize = 2000;

/// Every entry the store holds is a content entry — the store never inserts
/// Spacer entries (separator rows are a render-time concern).
/// A store that inserted separators would fail this count.
pub(super) fn content_entry_count(state: &AppState) -> usize {
    state.transcript.entries().len()
}

pub(super) fn push_user(state: &mut AppState, text: &str) {
    let entry = TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: text.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });
    state.transcript.push_entry(entry);
}

pub(super) fn push_assistant(state: &mut AppState, text: &str) {
    let entry = TranscriptEntry::Message(MessageEntry {
        role: MessageRole::Assistant,
        markdown: text.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });
    state.transcript.push_entry(entry);
}

/// Fold one streamed delta into the block the given index names: the cursor is
/// placed there, as a live stream's first chunk places it.
pub(super) fn stream_into(state: &mut AppState, index: usize, text: &str) {
    let inference = InferenceId::mint();
    state.transcript.assistant_stream_start = Some(index);
    state.transcript.assistant_stream_inference = Some(inference);
    state
        .record_fold
        .apply_answer_chunk(&mut state.transcript, inference, text);
}

/// Row count the message widget produces for a user prose entry at `width`.
pub(super) fn rendered_row_count(markdown: &str, width: usize) -> usize {
    let entry = TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    });
    crate::test_support::entry_rows(&entry, width)
}

/// Minimal tool entry for cap-boundary tests: carries no meaningful content.
pub(super) fn simple_tool_entry() -> TranscriptEntry {
    let call = ToolCall::new(
        ToolName("read".to_string()),
        agnt_runtime::tools::handler::ToolSource::Unknown,
        "",
    );
    TranscriptEntry::Tool(ToolEntry {
        call,
        preview: None,
        result: None,
        status: ItemStatus::InProgress,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

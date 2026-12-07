//! Shared fixtures for the resolver test modules.
//!
//! Holds the imports and the helpers every topical resolver test file needs.
//! Sub-files pull them in with `use super::*;`.

pub(super) use crate::protocol::contracts::UiMessageSnapshot;
pub(super) use crate::session::resolver::StoredEntry;
pub(super) use crate::session::tool_status::{ToolErrorKindMap, ToolStatus, ToolStatusMap};
pub(super) use crate::types::{
    AssistantContent, AssistantMessage, CallId, Message, Text, ToolCall, ToolFunction, ToolName,
    ToolResult, ToolResultContent, UserContent,
};
pub(super) use rig_memory::summary_author;
pub(super) use serde_json::json;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Helper function to convert rig messages to UI snapshots for testing.
/// Delegates to the actual hydrate_single_message function in resolver.rs.
pub(super) fn convert_rig_messages_to_snapshots(messages: &[Message]) -> Vec<UiMessageSnapshot> {
    let tool_results = std::collections::HashMap::new();
    let tool_success_map = std::collections::HashMap::new();
    let call_statuses = ToolStatusMap::new();
    let error_kinds = ToolErrorKindMap::new();
    let turns = std::collections::HashMap::new();
    let completions = std::collections::HashMap::new();
    let gates = std::collections::HashMap::new();
    let calls = super::resolver::CallFacts {
        results: &tool_results,
        success: &tool_success_map,
        statuses: &call_statuses,
        error_kinds: &error_kinds,
    };
    let mut drawn = std::collections::HashSet::new();
    messages
        .iter()
        .flat_map(|m| {
            super::resolver::hydrate_single_message(
                &StoredEntry::from(m.clone()),
                &calls,
                &turns,
                &completions,
                &gates,
                &mut drawn,
            )
        })
        .collect()
}

// -- Test Support

/// Hydrate `messages` into transcript snapshots, as a session with no recorded
/// statuses hydrates them: every row reads its stored verdict.
pub(super) fn hydrate(messages: &[Message], cwd: &std::path::Path) -> Vec<UiMessageSnapshot> {
    hydrate_with_statuses(messages, cwd, &ToolStatusMap::new())
}

/// Hydrate `messages` with the structural statuses `statuses` carries.
pub(super) fn hydrate_with_statuses(
    messages: &[Message],
    cwd: &std::path::Path,
    statuses: &ToolStatusMap,
) -> Vec<UiMessageSnapshot> {
    let entries: Vec<StoredEntry> = messages.iter().cloned().map(StoredEntry::from).collect();
    hydrate_entries_with_statuses(&entries, cwd, statuses)
}

/// Hydrate `entries` into transcript snapshots, as a session with no recorded
/// statuses hydrates them: every row reads its stored verdict.
pub(super) fn hydrate_entries(
    entries: &[StoredEntry],
    cwd: &std::path::Path,
) -> Vec<UiMessageSnapshot> {
    hydrate_entries_with_statuses(entries, cwd, &ToolStatusMap::new())
}

/// Hydrate `entries` with the structural statuses `statuses` carries.
pub(super) fn hydrate_entries_with_statuses(
    entries: &[StoredEntry],
    cwd: &std::path::Path,
    statuses: &ToolStatusMap,
) -> Vec<UiMessageSnapshot> {
    super::resolver::hydrate_transcript_messages(
        entries,
        cwd,
        statuses,
        &ToolErrorKindMap::new(),
        &[],
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    )
}

/// Hydrate `entries` with the gate narration `gates` carries, by call id.
pub(super) fn hydrate_entries_with_gates(
    entries: &[StoredEntry],
    cwd: &std::path::Path,
    gates: &std::collections::HashMap<String, agnt_kernel::PermissionRecord>,
) -> Vec<UiMessageSnapshot> {
    super::resolver::hydrate_transcript_messages(
        entries,
        cwd,
        &ToolStatusMap::new(),
        &ToolErrorKindMap::new(),
        &[],
        &std::collections::HashMap::new(),
        gates,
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

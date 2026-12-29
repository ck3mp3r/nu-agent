//! The summary's file lists, extracted from the calls our own tool registry
//! names.
//!
//! These tests pin which calls count, what each list holds, and the skip rule of
//! rig's own extractor.

use crate::conversation::compaction::file_ops;
use crate::types::{
    AssistantContent, AssistantMessage, CallId, Message, ToolCall, ToolFunction, ToolName,
};
use rig_memory::SummaryState;
use serde_json::json;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// An assistant message whose one call is `tool` with `arguments`.
fn call_message(tool: &str, arguments: serde_json::Value) -> Result<Message> {
    Ok(Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::ToolCall(ToolCall::new(
            CallId::from_wire("call-1"),
            ToolFunction::new(ToolName::new(tool)?, arguments),
        )),
    ])))
}

/// WHEN the summarized messages hold a call to `read` with a string `path`, THEN
/// the extraction SHALL list that path as read.
#[test]
fn test_conversation_compaction_file_ops_lists_a_read_path() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [call_message("read", json!({"path": "src/a.rs"}))?];

    // -- Exec
    let files = file_ops::file_lists(&messages, None);

    // -- Check
    assert_eq!(files.read_files, ["src/a.rs".to_owned()]);
    assert!(files.modified_files.is_empty());
    Ok(())
}

/// WHEN the summarized messages hold a call to `edit` with a string `path`, THEN
/// the extraction SHALL list that path as modified.
#[test]
fn test_conversation_compaction_file_ops_lists_an_edit_path() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [call_message("edit", json!({"path": "src/a.rs"}))?];

    // -- Exec
    let files = file_ops::file_lists(&messages, None);

    // -- Check
    assert!(files.read_files.is_empty());
    assert_eq!(files.modified_files, ["src/a.rs".to_owned()]);
    Ok(())
}

/// WHEN the calls name several paths, THEN the extraction SHALL keep each list
/// sorted.
#[test]
fn test_conversation_compaction_file_ops_keeps_each_list_sorted() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        call_message("read", json!({"path": "src/b.rs"}))?,
        call_message("read", json!({"path": "src/a.rs"}))?,
        call_message("edit", json!({"path": "src/z.rs"}))?,
        call_message("edit", json!({"path": "src/m.rs"}))?,
    ];

    // -- Exec
    let files = file_ops::file_lists(&messages, None);

    // -- Check
    assert_eq!(
        files.read_files,
        ["src/a.rs".to_owned(), "src/b.rs".to_owned()]
    );
    assert_eq!(
        files.modified_files,
        ["src/m.rs".to_owned(), "src/z.rs".to_owned()]
    );
    Ok(())
}

/// WHEN a path is both read and edited, THEN the extraction SHALL list it as
/// modified alone, whichever call comes first.
#[test]
fn test_conversation_compaction_file_ops_drops_a_read_path_that_is_edited() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        call_message("read", json!({"path": "src/a.rs"}))?,
        call_message("edit", json!({"path": "src/a.rs"}))?,
        call_message("edit", json!({"path": "src/b.rs"}))?,
        call_message("read", json!({"path": "src/b.rs"}))?,
    ];

    // -- Exec
    let files = file_ops::file_lists(&messages, None);

    // -- Check
    assert!(
        files.read_files.is_empty(),
        "a path that was edited is not listed as read, got: {:?}",
        files.read_files
    );
    assert_eq!(
        files.modified_files,
        ["src/a.rs".to_owned(), "src/b.rs".to_owned()]
    );
    Ok(())
}

/// WHEN a `path` is empty, over several lines, or not a string, THEN the
/// extraction SHALL skip that call.
#[test]
fn test_conversation_compaction_file_ops_skips_unusable_paths() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        call_message("read", json!({"path": ""}))?,
        call_message("read", json!({"path": "src/a.rs\nsrc/b.rs"}))?,
        call_message("edit", json!({"path": 7}))?,
        call_message("edit", json!({"file": "src/c.rs"}))?,
        call_message("read", json!({"path": "src/kept.rs"}))?,
    ];

    // -- Exec
    let files = file_ops::file_lists(&messages, None);

    // -- Check
    assert_eq!(files.read_files, ["src/kept.rs".to_owned()]);
    assert!(files.modified_files.is_empty());
    Ok(())
}

/// WHEN a call names a tool that is not our file tool, THEN the extraction SHALL
/// leave that call out.
#[test]
fn test_conversation_compaction_file_ops_ignores_other_tools() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        Message::user("read src/a.rs"),
        call_message("nu", json!({"path": "src/a.rs"}))?,
        call_message("glob", json!({"path": "src/**"}))?,
    ];

    // -- Exec
    let files = file_ops::file_lists(&messages, None);

    // -- Check
    assert!(files.read_files.is_empty());
    assert!(files.modified_files.is_empty());
    Ok(())
}

/// WHEN the previous summary lists files, THEN the extraction SHALL keep them
/// listed beside the ones the summarized messages name.
#[test]
fn test_conversation_compaction_file_ops_carries_the_previous_lists() -> Result<()> {
    // -- Setup & Fixtures: an earlier compaction read `src/old.rs` and changed
    // `src/old_edit.rs`; this one reads `src/new.rs` and edits `src/old.rs`.
    let previous = SummaryState {
        summary: String::new(),
        read_files: vec!["src/old.rs".to_owned()],
        modified_files: vec!["src/old_edit.rs".to_owned()],
    };
    let messages = [
        call_message("read", json!({"path": "src/new.rs"}))?,
        call_message("edit", json!({"path": "src/old.rs"}))?,
    ];

    // -- Exec
    let files = file_ops::file_lists(&messages, Some(&previous));

    // -- Check
    assert_eq!(files.read_files, ["src/new.rs".to_owned()]);
    assert_eq!(
        files.modified_files,
        ["src/old.rs".to_owned(), "src/old_edit.rs".to_owned()]
    );
    Ok(())
}

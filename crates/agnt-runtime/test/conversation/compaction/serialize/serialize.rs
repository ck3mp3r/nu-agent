//! The label grammar the summary request's serialization writes.
//!
//! These tests pin the labels the summary templates refer to: a system message
//! reads as `[System]:`, an assistant's thinking stands before its answer, and a
//! tool call keeps rig's `name(key=value, ...)` grammar.

use crate::conversation::compaction::serialize;
use crate::types::{
    AssistantContent, AssistantMessage, CallId, Message, Text, ToolCall, ToolFunction, ToolName,
};
use rig::completion::message::Reasoning;
use serde_json::json;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN `serialize::serialize_conversation` serializes a System message, THEN it
/// SHALL label it `[System]:` and SHALL NOT label it `[User]:`.
#[test]
fn test_conversation_compaction_serialize_system_message_is_labeled_system() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        Message::System {
            content: "you are terse".to_string(),
        },
        Message::user("hi"),
    ];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(text, "[System]: you are terse\n\n[User]: hi");
    assert!(
        !text.contains("[User]: you are terse"),
        "a system message must not read as a user message, got: {text}"
    );
    Ok(())
}

/// WHEN a System message carries no content, THEN the serialization SHALL add no
/// block for it.
#[test]
fn test_conversation_compaction_serialize_empty_system_message_adds_no_block() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        Message::System {
            content: String::new(),
        },
        Message::user("hi"),
    ];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(text, "[User]: hi");
    Ok(())
}

/// WHEN an assistant message carries thinking, THEN the serialization SHALL
/// block it as `[Assistant thinking]:` before the answer text.
#[test]
fn test_conversation_compaction_serialize_thinking_is_labeled_before_the_answer() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Reasoning(Reasoning::new("weigh the options")),
        AssistantContent::Text(Text::new("the answer")),
    ]))];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(
        text,
        "[Assistant thinking]: weigh the options\n\n[Assistant]: the answer"
    );
    Ok(())
}

/// WHEN an assistant message calls a tool, THEN the serialization SHALL keep
/// rig's call grammar: `name(key=value, ...)` under `[Assistant tool calls]:`.
#[test]
fn test_conversation_compaction_serialize_tool_calls_keep_the_rig_grammar() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Text(Text::new("checking")),
        AssistantContent::ToolCall(ToolCall::new(
            CallId::from_wire("call-1"),
            ToolFunction::new(ToolName::new("read_file")?, json!({"path": "/tmp/x"})),
        )),
    ]))];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(
        text,
        "[Assistant]: checking\n\n[Assistant tool calls]: read_file(path=\"/tmp/x\")"
    );
    Ok(())
}

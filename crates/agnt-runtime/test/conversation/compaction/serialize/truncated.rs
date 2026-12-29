//! The cap on a tool result and on an assistant's thinking in the summary
//! request's serialization.
//!
//! These tests pin the head-and-tail retention and the marker bytes the summary
//! templates read as a cut output.

use super::serialize_support_test::tool_result_message;

use crate::conversation::compaction::serialize;
use crate::types::{AssistantContent, AssistantMessage, Message, Text, UserContent};
use rig::completion::message::Reasoning;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN an assistant's thinking exceeds 2_000 characters, THEN the serialization
/// SHALL keep its head and its tail, each half the cap, around rig's truncation
/// marker with the count.
#[test]
fn test_conversation_compaction_serialize_thinking_is_capped_with_the_rig_marker() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Reasoning(Reasoning::new("A".repeat(2_500))),
        AssistantContent::Text(Text::new("the answer")),
    ]))];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(
        text,
        format!(
            "[Assistant thinking]: {}\n\n[... 500 more characters truncated]\n\n{}\n\n[Assistant]: the answer",
            "A".repeat(1_000),
            "A".repeat(1_000)
        )
    );
    Ok(())
}

/// WHEN a tool result exceeds 2_000 characters, THEN the serialization SHALL keep
/// its head and its tail, each half the cap, append rig's marker bytes between
/// them, and keep the message's text block after it.
#[test]
fn test_conversation_compaction_serialize_tool_result_is_capped_with_the_rig_marker() -> Result<()>
{
    // -- Setup & Fixtures
    let mut message = tool_result_message("B".repeat(2_500))?;
    let Message::User { content } = &mut message else {
        return Err("the fixture is a user message".into());
    };
    content.push(UserContent::Text(Text::new("look")));
    let messages = [message];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(
        text,
        format!(
            "[Tool result]: {}\n\n[... 500 more characters truncated]\n\n{}\n\n[User]: look",
            "B".repeat(1_000),
            "B".repeat(1_000)
        )
    );
    Ok(())
}

/// WHEN a tool result runs over the cap, THEN the serialization SHALL keep the
/// first half and the last half of the cap around the marker, so the outcome at
/// the end of the output survives.
#[test]
fn test_conversation_compaction_serialize_truncated_keeps_the_head_and_the_tail() -> Result<()> {
    // -- Setup & Fixtures: 3_008 UTF-16 units: 4 of head, 3_000 of filler, 4 of
    // tail, against a 2_000-unit cap.
    let messages = [tool_result_message(format!(
        "HEAD{}TAIL",
        "x".repeat(3_000)
    ))?];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check: 1_000 units from each end, and the count of the 1_008 left out.
    assert_eq!(
        text,
        format!(
            "[Tool result]: HEAD{}\n\n[... 1008 more characters truncated]\n\n{}TAIL",
            "x".repeat(996),
            "x".repeat(996)
        )
    );
    Ok(())
}

/// WHEN a tool result holds exactly the cap's worth of characters, THEN the
/// serialization SHALL keep it unchanged with no marker.
#[test]
fn test_conversation_compaction_serialize_truncated_keeps_text_within_the_cap() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [tool_result_message("C".repeat(2_000))?];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check
    assert_eq!(text, format!("[Tool result]: {}", "C".repeat(2_000)));
    Ok(())
}

/// WHEN a character would straddle either cut, THEN the serialization SHALL
/// leave that character out whole and name the count of what it left out.
#[test]
fn test_conversation_compaction_serialize_truncated_never_splits_a_character() -> Result<()> {
    // -- Setup & Fixtures: 2_201 UTF-16 units, one of head plus 1_100 two-unit
    // characters, against a 2_000-unit cap.
    let messages = [tool_result_message(format!(
        "a{}",
        "\u{1f600}".repeat(1_100)
    ))?];

    // -- Exec
    let text = serialize::serialize_conversation(&messages);

    // -- Check: the head stops one character short of its half so no character is
    // cut, and the marker names the 202 units that leaves out.
    assert_eq!(
        text,
        format!(
            "[Tool result]: a{}\n\n[... 202 more characters truncated]\n\n{}",
            "\u{1f600}".repeat(499),
            "\u{1f600}".repeat(500)
        )
    );
    Ok(())
}

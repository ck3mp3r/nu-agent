//! The summary request's own serialization of a conversation, and its fit to the
//! model's input budget.
//!
//! Both are nu-agent's: rig-memory labels a system message `[User]:` and drops an
//! assistant's reasoning, and its fitter cuts the oldest characters mid-message.
//! These tests pin the label grammar the summary templates refer to, the marker
//! bytes the templates read as a made call, and the fit at message boundaries.

use crate::conversation::compaction::compactor::resolve_model_spec;
use crate::conversation::compaction::serialize;
use crate::types::{
    AssistantContent, AssistantMessage, CallId, Message, Text, ToolCall, ToolFunction, ToolName,
    ToolResult, ToolResultContent, UserContent,
};
use rig::catalog::ModelSpec;
use rig::completion::message::Reasoning;
use serde_json::json;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The summary budget `summary::SUMMARY_TOKENS` feeds the fitter.
const SUMMARY_TOKENS: u64 = 32_768;

// region:    --- Test Support

/// A model whose fit budget is hand-computable and small: window 20_000, output
/// limit 1_000.
///
/// The room is `max(20_000 - 16_384, 20_000 / 2) = 10_000` tokens, the reply at
/// most `min(32_768, 1_000, 10_000 / 2) = 1_000`, so the text gets
/// `(10_000 - 1_000) * 3 = 27_000` characters.
fn small_budget_spec() -> Result<ModelSpec> {
    resolve_model_spec("openai", "small-budget", Some(20_000), Some(1_000), None)
        .ok_or_else(|| "openai should resolve to a registered provider id".into())
}

/// A model that declares no limits at all, so the fit knows no budget.
fn unbounded_spec() -> Result<ModelSpec> {
    resolve_model_spec("openai", "no-limits", None, None, None)
        .ok_or_else(|| "openai should resolve to a registered provider id".into())
}

/// The UTF-16 length of `text`: the unit the fit and both caps count in.
fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A user message carrying the tool result `text`.
fn tool_result_message(text: String) -> Result<Message> {
    Ok(Message::User {
        content: vec![UserContent::ToolResult(ToolResult {
            call: CallId::from_wire("call-1"),
            name: ToolName::new("nu")?,
            content: vec![ToolResultContent::Text(Text::new(text))],
            is_error: false,
        })],
    })
}

/// One message of the `marker` turn, long enough that the fit must choose.
fn long_message(index: usize) -> Message {
    Message::user(format!("start-{index} {} end-{index}", "x".repeat(10_000)))
}

/// The serialization of one message of the `marker` turn, as the fit emits it.
fn long_block(index: usize) -> String {
    format!("[User]: start-{index} {} end-{index}", "x".repeat(10_000))
}

// endregion: --- Test Support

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

/// WHEN an assistant's thinking exceeds 2_000 characters, THEN the serialization
/// SHALL keep its head and append rig's truncation marker with the count.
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
            "[Assistant thinking]: {}\n\n[... 500 more characters truncated]\n\n[Assistant]: the answer",
            "A".repeat(2_000)
        )
    );
    Ok(())
}

/// WHEN a tool result exceeds 2_000 characters, THEN the serialization SHALL keep
/// its head, append rig's marker bytes, and keep the message's text block after
/// it.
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
            "[Tool result]: {}\n\n[... 500 more characters truncated]\n\n[User]: look",
            "B".repeat(2_000)
        )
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

/// WHEN the serialized slice fits the budget, THEN `serialize::fit` SHALL return
/// the serialization unchanged with rig's `most` semantics.
#[test]
fn test_conversation_compaction_serialize_fit_passes_a_slice_that_fits() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        Message::user("first question"),
        Message::assistant("first answer"),
    ];
    let serialized = serialize::serialize_conversation(&messages);

    // -- Exec
    let (bounded, most) = serialize::fit(&messages, &small_budget_spec()?, SUMMARY_TOKENS);
    let (unbounded, unknown) = serialize::fit(&messages, &unbounded_spec()?, SUMMARY_TOKENS);

    // -- Check: a slice that fits is not touched, and `most` is the reply limit
    // only when the spec knows a limit.
    assert_eq!(bounded, serialized);
    assert_eq!(most, Some(1_000), "the reply limit held to the room");
    assert_eq!(unbounded, serialized);
    assert_eq!(unknown, None, "no known limit asks for no reply limit");
    Ok(())
}

/// WHEN a spec with a known input limit is given, THEN the fit budget SHALL match
/// the replicated formula: 27_000 characters for a 20_000-token window.
#[test]
fn test_conversation_compaction_serialize_fit_budget_matches_the_replicated_formula() -> Result<()>
{
    // -- Setup & Fixtures: the serialization is `len(filler) + 27` characters.
    let spec = small_budget_spec()?;
    let at_budget = [
        Message::user("x".repeat(26_973)),
        Message::assistant("TAIL"),
    ];
    let over_budget = [
        Message::user("x".repeat(26_974)),
        Message::assistant("TAIL"),
    ];
    assert_eq!(
        utf16_len(&serialize::serialize_conversation(&at_budget)),
        27_000
    );
    assert_eq!(
        utf16_len(&serialize::serialize_conversation(&over_budget)),
        27_001
    );

    // -- Exec
    let (kept, _) = serialize::fit(&at_budget, &spec, SUMMARY_TOKENS);
    let (fitted, _) = serialize::fit(&over_budget, &spec, SUMMARY_TOKENS);

    // -- Check
    assert!(
        !kept.contains("left out"),
        "a slice exactly at the budget needs no drop, got: {kept}"
    );
    assert_eq!(
        fitted, "[... 1 older messages were left out of this summary request]\n\n[Assistant]: TAIL",
        "one character over the budget drops the oldest message"
    );
    Ok(())
}

/// WHEN a spec knows no limit, THEN the fit budget SHALL be 400_000 characters
/// and SHALL ask for no reply limit.
#[test]
fn test_conversation_compaction_serialize_fit_without_a_known_limit_allows_400_000_chars()
-> Result<()> {
    // -- Setup & Fixtures
    let spec = unbounded_spec()?;
    let at_budget = [
        Message::user("x".repeat(399_973)),
        Message::assistant("TAIL"),
    ];
    let over_budget = [
        Message::user("x".repeat(399_974)),
        Message::assistant("TAIL"),
    ];

    // -- Exec
    let (kept, most) = serialize::fit(&at_budget, &spec, SUMMARY_TOKENS);
    let (fitted, _) = serialize::fit(&over_budget, &spec, SUMMARY_TOKENS);

    // -- Check
    assert_eq!(most, None);
    assert!(
        !kept.contains("left out"),
        "a slice exactly at 400_000 characters fits"
    );
    assert!(
        fitted.starts_with("[... 1 older messages were left out of this summary request]"),
        "one character over 400_000 drops the oldest message, got: {}",
        &fitted[..80.min(fitted.len())]
    );
    Ok(())
}

/// WHEN the fit exceeds the budget, THEN it SHALL keep whole newest messages and
/// SHALL name how many older messages it left out.
#[test]
fn test_conversation_compaction_serialize_fit_keeps_whole_newest_messages() -> Result<()> {
    // -- Setup & Fixtures: four blocks of 10_024 characters each against a
    // 27_000-character budget, so the two newest are kept.
    let spec = small_budget_spec()?;
    let messages = [
        long_message(1),
        long_message(2),
        long_message(3),
        long_message(4),
    ];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check: one header naming the two dropped messages, then the two newest
    // blocks verbatim, so no block is cut mid-message.
    assert_eq!(
        fitted,
        format!(
            "[... 2 older messages were left out of this summary request]\n\n{}\n\n{}",
            long_block(3),
            long_block(4)
        )
    );
    Ok(())
}

/// WHEN the newest message alone exceeds the budget, THEN the fit SHALL keep it
/// whole and drop the older ones.
#[test]
fn test_conversation_compaction_serialize_fit_keeps_the_newest_message_whole() -> Result<()> {
    // -- Setup & Fixtures: a 30_000-character newest message against a
    // 27_000-character budget.
    let spec = small_budget_spec()?;
    let newest = Message::assistant(format!("TAILSTART {} TAILEND", "x".repeat(30_000)));
    let messages = [Message::user("OLDESTMARK"), newest];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check
    assert!(
        fitted.starts_with("[... 1 older messages were left out of this summary request]"),
        "the older message is named as left out, got: {}",
        &fitted[..80.min(fitted.len())]
    );
    assert!(
        fitted.contains(&format!("TAILSTART {} TAILEND", "x".repeat(30_000))),
        "the newest message is kept whole, not cut"
    );
    assert!(
        !fitted.contains("OLDESTMARK"),
        "the older message is dropped whole"
    );
    Ok(())
}

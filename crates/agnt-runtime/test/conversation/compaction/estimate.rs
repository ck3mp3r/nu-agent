//! The token estimate the compaction trigger compares against the model's input
//! limit: the messages, plus the request's fixed inputs when the run carries
//! them.

use crate::conversation::compaction::estimate::estimate_request_tokens;
use crate::types::Message;
use rig_memory::request_tokens;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A short slice: two messages the estimate counts.
fn slice() -> [Message; 2] {
    [
        Message::user("what does the resolver do"),
        Message::assistant("it picks the model"),
    ]
}

/// A preamble of 8 characters: `provider_tokens(8) = ceil(16 / 7) = 3`.
const SYSTEM: &str = "PREAMBLE";

/// Tool definitions as 2 characters: `provider_tokens(2) = ceil(4 / 7) = 1`.
const TOOLS: &str = "[]";

/// WHEN the run carries a preamble and tool definitions, THEN the estimate SHALL
/// add the tokens of both to the message count.
#[test]
fn test_conversation_compaction_estimate_request_tokens_counts_the_fixed_inputs() -> Result<()> {
    // -- Setup & Fixtures
    let messages = slice();
    let without = estimate_request_tokens(&messages, None, None, None);

    // -- Exec
    let with = estimate_request_tokens(&messages, None, Some(SYSTEM), Some(TOOLS));

    // -- Check: 8 characters at 3.5 a token is 3, and 2 characters is 1.
    assert_eq!(
        with,
        without + 4,
        "the preamble and the tool definitions are added to the message count"
    );
    assert_eq!(
        with,
        request_tokens((Some(SYSTEM), Some(TOOLS)), &messages, None),
        "the count is rig's own"
    );
    Ok(())
}

/// WHEN the run carries no preamble and no tool definitions, THEN the estimate
/// SHALL equal the message-only count.
#[test]
fn test_conversation_compaction_estimate_request_tokens_counts_messages_alone() -> Result<()> {
    // -- Setup & Fixtures
    let messages = slice();

    // -- Exec
    let estimate = estimate_request_tokens(&messages, None, None, None);

    // -- Check
    assert_eq!(
        estimate,
        request_tokens((None, None), &messages, None),
        "a run with no fixed inputs counts the messages alone"
    );
    assert!(estimate > 0, "the slice is not empty of tokens");
    Ok(())
}

/// WHEN the preamble or the tool set is empty, THEN the estimate SHALL count the
/// messages alone: an empty input is no input.
#[test]
fn test_conversation_compaction_estimate_request_tokens_skips_empty_inputs() -> Result<()> {
    // -- Setup & Fixtures
    let messages = slice();
    let bare = estimate_request_tokens(&messages, None, None, None);

    // -- Exec
    let empty_system = estimate_request_tokens(&messages, None, Some(""), Some(TOOLS));
    let empty_tools = estimate_request_tokens(&messages, None, Some(SYSTEM), Some(""));

    // -- Check
    assert_eq!(empty_system, bare + 1, "only the tool definitions count");
    assert_eq!(empty_tools, bare + 3, "only the preamble counts");
    Ok(())
}

/// WHEN the provider reported usage the decision anchors on, THEN the estimate
/// SHALL count that usage plus the messages since, and SHALL NOT add the fixed
/// inputs again: the reported usage already holds them.
#[test]
fn test_conversation_compaction_estimate_request_tokens_keeps_the_anchor() -> Result<()> {
    // -- Setup & Fixtures: the usage reported for the first message.
    let messages = slice();
    let anchor = Some((1_000, 0));

    // -- Exec
    let anchored = estimate_request_tokens(&messages, anchor, Some(SYSTEM), Some(TOOLS));
    let tail = estimate_request_tokens(&messages[1..], None, None, None);

    // -- Check
    assert_eq!(
        anchored,
        1_000 + tail,
        "an anchored estimate counts the reported usage and the messages after it"
    );
    Ok(())
}

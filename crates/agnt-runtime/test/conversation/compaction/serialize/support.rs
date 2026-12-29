//! Shared fixtures for the serialize test modules.
//!
//! Holds the models with hand-computable fit budgets, the tool-result builder,
//! and the long-message fixtures every topical serialize test file needs.

use crate::conversation::compaction::compactor::resolve_model_spec;
use crate::types::{CallId, Message, Text, ToolName, ToolResult, ToolResultContent, UserContent};
use rig::catalog::ModelSpec;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The summary budget `summary::SUMMARY_TOKENS` feeds the fitter.
pub(super) const SUMMARY_TOKENS: u64 = 32_768;

// region:    --- Test Support

/// A model whose fit budget is hand-computable and small: window 20_000, output
/// limit 1_000.
///
/// The room is `max(20_000 - 16_384, 20_000 / 2) = 10_000` tokens, the reply at
/// most `min(32_768, 1_000, 10_000 / 2) = 1_000`, so the text gets
/// `(10_000 - 1_000) * 3 = 27_000` characters.
pub(super) fn small_budget_spec() -> Result<ModelSpec> {
    resolve_model_spec("openai", "small-budget", Some(20_000), Some(1_000), None)
        .ok_or_else(|| "openai should resolve to a registered provider id".into())
}

/// A model that declares no limits at all, so the fit knows no budget.
pub(super) fn unbounded_spec() -> Result<ModelSpec> {
    resolve_model_spec("openai", "no-limits", None, None, None)
        .ok_or_else(|| "openai should resolve to a registered provider id".into())
}

/// The UTF-16 length of `text`: the unit the fit and both caps count in.
pub(super) fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A user message carrying the tool result `text`.
pub(super) fn tool_result_message(text: String) -> Result<Message> {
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
pub(super) fn long_message(index: usize) -> Message {
    Message::user(format!("start-{index} {} end-{index}", "x".repeat(10_000)))
}

/// The serialization of one message of the `marker` turn, as the fit emits it.
pub(super) fn long_block(index: usize) -> String {
    format!("[User]: start-{index} {} end-{index}", "x".repeat(10_000))
}

// endregion: --- Test Support

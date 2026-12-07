//! The compaction's serialization of a conversation, and its fit to a model's
//! input budget.
//!
//! A summary request reads the conversation as labeled text: each message is a
//! block under a role label, and the blocks are joined by a blank line. The text
//! is then fitted to the model as whole messages from the newest back, behind one
//! line that names how many older messages were left out.
//!
//! nu-agent owns both steps. rig-memory's serializer labels a system message
//! `[User]:` and drops an assistant's reasoning
//! (rig-memory-0.47.2/src/compaction/pi.rs:502-553), so the summarizer reads
//! facts the user never said and loses the assistant's rationale; its fitter cuts
//! the oldest characters of the text, mid-message and behind one count line
//! (rig-memory-0.47.2/src/compaction.rs:109-146), so the summary is told to quote
//! what the model never saw. This module keeps rig's label grammar and its
//! truncation marker, so the summary templates keep describing the same
//! transcript shape.

use core::borrow::Borrow;

use rig::catalog::ModelSpec;

use crate::types::{AssistantContent, AssistantMessage, Message, ToolCall, UserContent};

/// The most UTF-16 code units of one tool result a summary request shows: rig's
/// own cap (rig-memory-0.47.2/src/compaction/pi.rs:475).
const TOOL_RESULT_MAX_CHARS: usize = 2_000;

/// The most UTF-16 code units of an assistant's thinking a summary request
/// shows: the cap the tool results get, so no one block crowds out the rest.
const THINKING_MAX_CHARS: usize = 2_000;

/// The reply reserve the fit takes off the model's input limit, in tokens
/// (rig-memory-0.47.2/src/compaction.rs:116-133).
const REPLY_RESERVE_TOKENS: u64 = 16_384;

/// How many characters a token buys in the fitted text: the ratio rig budgets
/// with (rig-memory-0.47.2/src/compaction.rs:115).
const CHARS_PER_TOKEN: u64 = 3;

/// The text a fit allows a model that declares no input limit: rig's own cap
/// (rig-memory-0.47.2/src/compaction.rs:121).
const UNBOUNDED_CHARS: usize = 400_000;

/// The bytes between two blocks: one blank line, as rig separates them.
const BLOCK_SEPARATOR: &str = "\n\n";

/// `messages` as labeled text, so the model reads the conversation rather than
/// continues it.
///
/// A system message is `[System]:`, an assistant's thinking `[Assistant
/// thinking]:`, its answer `[Assistant]:`, its calls `[Assistant tool calls]:`,
/// a tool result `[Tool result]:`, and a user's own words `[User]:`. Thinking and
/// tool results are capped, each saying how much it left out.
pub(crate) fn serialize_conversation(messages: &[impl Borrow<Message>]) -> String {
    messages
        .iter()
        .flat_map(|message| message_blocks(message.borrow()))
        .collect::<Vec<_>>()
        .join(BLOCK_SEPARATOR)
}

/// `messages` serialized and fitted to `spec`, with the output limit to ask for.
///
/// The fit keeps whole messages, newest first, while they fit the character
/// budget its spec derives; the newest message is kept even when it alone is over
/// the budget, because a message is never cut. When older messages are left out,
/// one header line names how many. The header itself is not budgeted: it costs a
/// few characters over.
///
/// The output limit is `None` when the spec knows neither an output limit nor a
/// context window, which is rig's rule
/// (rig-memory-0.47.2/src/compaction.rs:137-139).
pub(crate) fn fit(
    messages: &[impl Borrow<Message>],
    spec: &ModelSpec,
    summary_tokens: u64,
) -> (String, Option<u64>) {
    let blocks = messages
        .iter()
        .map(|message| message_blocks(message.borrow()).join(BLOCK_SEPARATOR))
        .filter(|block| !block.is_empty())
        .collect::<Vec<_>>();
    let (budget, most) = budget(spec, summary_tokens);
    let kept = kept_from_end(&blocks, budget);
    let dropped = blocks.len() - kept;
    let fitted = if dropped == 0 {
        serialize_conversation(messages)
    } else {
        let kept_text = blocks
            .get(blocks.len() - kept..)
            .unwrap_or_default()
            .join(BLOCK_SEPARATOR);
        format!("{}{BLOCK_SEPARATOR}{kept_text}", left_out_header(dropped))
    };
    let known = spec.max_output_tokens.is_some() || spec.context_window.is_some();
    (fitted, known.then_some(most))
}

// region:    --- Support

/// `message`'s blocks, in the order the role's parts read.
fn message_blocks(message: &Message) -> Vec<String> {
    match message {
        Message::System { content } if !content.is_empty() => {
            vec![format!("[System]: {content}")]
        }
        Message::System { .. } => Vec::new(),
        Message::User { content } => user_blocks(content),
        Message::Assistant(reply) => assistant_blocks(reply),
    }
}

/// A user message's blocks: its tool results, then its own words, as rig orders
/// them.
fn user_blocks(content: &[UserContent]) -> Vec<String> {
    let mut blocks = Vec::new();
    for result in content.iter().filter_map(UserContent::as_tool_result) {
        let text = result
            .content
            .iter()
            .map(|part| part.to_text(""))
            .collect::<String>();
        if !text.is_empty() {
            blocks.push(format!(
                "[Tool result]: {}",
                truncated(&text, TOOL_RESULT_MAX_CHARS)
            ));
        }
    }
    let text = content
        .iter()
        .filter_map(|part| match part {
            UserContent::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect::<String>();
    if !text.is_empty() {
        blocks.push(format!("[User]: {text}"));
    }
    blocks
}

/// An assistant message's blocks: its thinking, its answer, then its calls. A
/// redacted reasoning block has no text to show.
fn assistant_blocks(reply: &AssistantMessage) -> Vec<String> {
    let mut blocks = Vec::new();
    let thinking = reply
        .content
        .iter()
        .filter_map(|part| match part {
            AssistantContent::Reasoning(reasoning) if !reasoning.redacted => {
                Some(reasoning.text.as_str())
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    if !thinking.trim().is_empty() {
        blocks.push(format!(
            "[Assistant thinking]: {}",
            truncated(&thinking, THINKING_MAX_CHARS)
        ));
    }
    let text = reply
        .content
        .iter()
        .filter_map(AssistantContent::as_text)
        .collect::<Vec<_>>()
        .join("\n");
    if !text.is_empty() {
        blocks.push(format!("[Assistant]: {text}"));
    }
    let calls = reply.tool_calls().map(call_label).collect::<Vec<_>>();
    if !calls.is_empty() {
        blocks.push(format!("[Assistant tool calls]: {}", calls.join("; ")));
    }
    blocks
}

/// `call` as `name(key=value, ...)`: rig's label grammar for a call.
fn call_label(call: &ToolCall) -> String {
    let arguments = call
        .function
        .arguments
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>();
    format!("{}({})", call.function.name.as_str(), arguments.join(", "))
}

/// `text` cut to `max_chars` UTF-16 code units, saying how many more there were.
/// A character that would straddle the cut is left out whole.
fn truncated(text: &str, max_chars: usize) -> String {
    let total = text.encode_utf16().count();
    if total <= max_chars {
        return text.to_owned();
    }
    let mut units = 0;
    let mut end = 0;
    for (at, character) in text.char_indices() {
        units += character.len_utf16();
        if units > max_chars {
            break;
        }
        end = at + character.len_utf8();
    }
    format!(
        "{}{BLOCK_SEPARATOR}[... {} more characters truncated]",
        text.get(..end).unwrap_or_default(),
        total - max_chars
    )
}

/// How many of the newest `blocks` fit `budget` characters, counted with the
/// blank lines between them. Always at least one when there is any block.
fn kept_from_end(blocks: &[String], budget: usize) -> usize {
    let mut kept = 0;
    let mut chars = 0;
    for block in blocks.iter().rev() {
        let cost = block.encode_utf16().count() + if kept == 0 { 0 } else { BLOCK_SEPARATOR.len() };
        if kept > 0 && chars + cost > budget {
            break;
        }
        chars += cost;
        kept += 1;
    }
    kept
}

/// The header before the kept text, naming the `dropped` older messages.
fn left_out_header(dropped: usize) -> String {
    format!("[... {dropped} older messages were left out of this summary request]")
}

/// The character budget of `spec` and the output limit to ask for, derived as rig
/// derives them (rig-memory-0.47.2/src/compaction.rs:109-133): the room below a
/// reply reserve of 16_384 tokens, or half the input limit when that is more, is
/// split, the reply getting at most half; the text gets the rest at three
/// characters a token, but never less than 16_384 tokens or an eighth of the
/// input limit, whichever is smaller; with no limit known, 400_000 characters.
fn budget(spec: &ModelSpec, summary_tokens: u64) -> (usize, u64) {
    let chars =
        |tokens: u64| usize::try_from(tokens.saturating_mul(CHARS_PER_TOKEN)).unwrap_or(usize::MAX);
    let most = spec
        .output_limit()
        .map_or(summary_tokens, |limit| summary_tokens.min(u64::from(limit)));
    let Some(limit) = spec.input_limit().map(u64::from) else {
        return (UNBOUNDED_CHARS, most);
    };
    let room = limit.saturating_sub(REPLY_RESERVE_TOKENS).max(limit / 2);
    let most = most.min(room / 2);
    let least = chars(REPLY_RESERVE_TOKENS.min(limit / 8));
    (chars(room.saturating_sub(most)).max(least), most)
}

// endregion: --- Support

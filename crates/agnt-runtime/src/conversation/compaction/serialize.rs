//! The compaction's serialization of a conversation, and its fit to a model's
//! input budget.
//!
//! A summary request reads the conversation as labeled text: each message is a
//! block under a role label, and the blocks are joined by a blank line. The text
//! is then fitted to the model as whole blocks from the newest back, behind one
//! line that names how many older blocks were left out. The user's own words are
//! the one kind the fit budgets apart, because a summary that never reads the
//! request cannot restate its goal.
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
    join_blocks(blocks_of(messages).iter())
}

/// `messages` serialized and fitted to `spec`, with the output limit to ask for.
///
/// The fit keeps whole blocks, newest first, while they fit the character budget
/// its spec derives; a kind of block that holds any keeps its newest one even
/// when that block alone is over the budget, because a block is never cut. The
/// user's own words are budgeted apart from the rest: every `[User]:` block the
/// budget holds is kept even when the other blocks crowd it out, and when the
/// user text alone is over the budget its newest blocks are kept, at least the
/// newest. When blocks are left out, one header line names how many. The header
/// itself is not budgeted: it costs a few characters over.
///
/// The output limit is `None` when the spec knows neither an output limit nor a
/// context window, which is rig's rule
/// (rig-memory-0.47.2/src/compaction.rs:137-139).
pub(crate) fn fit(
    messages: &[impl Borrow<Message>],
    spec: &ModelSpec,
    summary_tokens: u64,
) -> (String, Option<u64>) {
    let blocks = blocks_of(messages);
    let (budget, most) = budget(spec, summary_tokens);
    let kept = kept_blocks(&blocks, budget);
    let dropped = kept.iter().filter(|keep| !**keep).count();
    let fitted = if dropped == 0 {
        serialize_conversation(messages)
    } else {
        let text = join_blocks(
            blocks
                .iter()
                .zip(&kept)
                .filter_map(|(block, keep)| keep.then_some(block)),
        );
        format!("{}{BLOCK_SEPARATOR}{text}", left_out_header(dropped))
    };
    let known = spec.max_output_tokens.is_some() || spec.context_window.is_some();
    (fitted, known.then_some(most))
}

// region:    --- Support

/// One block of the serialized conversation: the label it reads under and the
/// text the summary request shows, label included.
struct Block {
    label: Label,
    rendered: String,
}

impl Block {
    /// `text` under `label`, as the summary request shows it.
    fn new(label: Label, text: &str) -> Self {
        Self {
            label,
            rendered: format!("{}: {text}", label.as_str()),
        }
    }

    /// Whether the block holds the user's own words: the one kind the fit keeps
    /// apart from the rest.
    fn is_user_text(&self) -> bool {
        self.label == Label::User
    }
}

/// The role label a [`Block`] reads under: rig's label grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    System,
    ToolResult,
    User,
    Thinking,
    Assistant,
    ToolCalls,
}

impl Label {
    /// The label as the serialized text writes it.
    fn as_str(self) -> &'static str {
        match self {
            Self::System => "[System]",
            Self::ToolResult => "[Tool result]",
            Self::User => "[User]",
            Self::Thinking => "[Assistant thinking]",
            Self::Assistant => "[Assistant]",
            Self::ToolCalls => "[Assistant tool calls]",
        }
    }
}

/// Every block of `messages`, in the order the roles' parts read.
fn blocks_of(messages: &[impl Borrow<Message>]) -> Vec<Block> {
    messages
        .iter()
        .flat_map(|message| message_blocks(message.borrow()))
        .collect()
}

/// `blocks` as the summary request shows them, in their own order, joined by the
/// blank line between them.
fn join_blocks<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> String {
    blocks
        .into_iter()
        .map(|block| block.rendered.as_str())
        .collect::<Vec<_>>()
        .join(BLOCK_SEPARATOR)
}

/// `message`'s blocks, in the order the role's parts read.
fn message_blocks(message: &Message) -> Vec<Block> {
    match message {
        Message::System { content } if !content.is_empty() => {
            vec![Block::new(Label::System, content)]
        }
        Message::System { .. } => Vec::new(),
        Message::User { content } => user_blocks(content),
        Message::Assistant(reply) => assistant_blocks(reply),
    }
}

/// A user message's blocks: its tool results, then its own words, as rig orders
/// them.
fn user_blocks(content: &[UserContent]) -> Vec<Block> {
    let mut blocks = Vec::new();
    for result in content.iter().filter_map(UserContent::as_tool_result) {
        let text = result
            .content
            .iter()
            .map(|part| part.to_text(""))
            .collect::<String>();
        if !text.is_empty() {
            blocks.push(Block::new(
                Label::ToolResult,
                &truncated(&text, TOOL_RESULT_MAX_CHARS),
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
        blocks.push(Block::new(Label::User, &text));
    }
    blocks
}

/// An assistant message's blocks: its thinking, its answer, then its calls. A
/// redacted reasoning block has no text to show.
fn assistant_blocks(reply: &AssistantMessage) -> Vec<Block> {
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
        blocks.push(Block::new(
            Label::Thinking,
            &truncated(&thinking, THINKING_MAX_CHARS),
        ));
    }
    let text = reply
        .content
        .iter()
        .filter_map(AssistantContent::as_text)
        .collect::<Vec<_>>()
        .join("\n");
    if !text.is_empty() {
        blocks.push(Block::new(Label::Assistant, &text));
    }
    let calls = reply.tool_calls().map(call_label).collect::<Vec<_>>();
    if !calls.is_empty() {
        blocks.push(Block::new(Label::ToolCalls, &calls.join("; ")));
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

/// `text` cut to `max_chars` UTF-16 code units: its head and its tail are kept,
/// each half of the cap, with one line between them saying how many characters
/// were left out. A character that would straddle either cut is left out whole.
///
/// The tail is the half that carries an outcome: a build failure, a test
/// summary, a command's last line.
fn truncated(text: &str, max_chars: usize) -> String {
    let total = utf16_len(text);
    if total <= max_chars {
        return text.to_owned();
    }
    let half = max_chars / 2;
    let head = text.get(..head_end(text, half)).unwrap_or_default();
    let tail = text.get(tail_start(text, half)..).unwrap_or_default();
    let omitted = total.saturating_sub(utf16_len(head) + utf16_len(tail));
    format!(
        "{head}{BLOCK_SEPARATOR}[... {omitted} more characters truncated]{BLOCK_SEPARATOR}{tail}"
    )
}

/// The byte index where the first `max_units` UTF-16 code units of `text` end.
fn head_end(text: &str, max_units: usize) -> usize {
    let mut units = 0;
    let mut end = 0;
    for (at, character) in text.char_indices() {
        units += character.len_utf16();
        if units > max_units {
            break;
        }
        end = at + character.len_utf8();
    }
    end
}

/// The byte index where the last `max_units` UTF-16 code units of `text` start.
fn tail_start(text: &str, max_units: usize) -> usize {
    let mut units = 0;
    let mut start = text.len();
    for (at, character) in text.char_indices().rev() {
        units += character.len_utf16();
        if units > max_units {
            break;
        }
        start = at;
    }
    start
}

/// How many UTF-16 code units `text` holds: the unit the fit budgets in.
fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Which of `blocks` the fit keeps, in the blocks' own order.
///
/// The user's own words and the rest are budgeted apart, so the request the
/// summary has to restate survives the other blocks crowding it out.
fn kept_blocks(blocks: &[Block], budget: usize) -> Vec<bool> {
    let mut kept = vec![false; blocks.len()];
    let user = indexes(blocks, Block::is_user_text);
    let other = indexes(blocks, |block| !block.is_user_text());
    for at in kept_from_end(blocks, &user, budget)
        .into_iter()
        .chain(kept_from_end(blocks, &other, budget))
    {
        kept[at] = true;
    }
    kept
}

/// The indexes of the `blocks` that `wanted` takes, in their own order.
fn indexes(blocks: &[Block], wanted: impl Fn(&Block) -> bool) -> Vec<usize> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| wanted(block))
        .map(|(at, _)| at)
        .collect()
}

/// The `indexes` the newest-first walk keeps: whole blocks while they fit
/// `budget` characters, counted with the blank lines between them. Always at
/// least the newest one when there is any, because a block is never cut.
fn kept_from_end(blocks: &[Block], indexes: &[usize], budget: usize) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut chars = 0;
    for &at in indexes.iter().rev() {
        let first = kept.is_empty();
        let cost = utf16_len(&blocks[at].rendered) + if first { 0 } else { BLOCK_SEPARATOR.len() };
        if !first && chars + cost > budget {
            break;
        }
        chars += cost;
        kept.push(at);
    }
    kept
}

/// The header before the kept text, naming the `dropped` blocks left out.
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

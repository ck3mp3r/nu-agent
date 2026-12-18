//! The static fact panels: what `/status` and `/help` print in the composer's place.
//!
//! The rows are drawn from the cells the mode read, never from a rendered line:
//! the numbers are the runtime's, and every word around them is this view's. Each
//! row carries the role its part plays, and the seam paints it.

use agnt_render::transcript::ir::{ContentLine, Span, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::facts::SessionFacts;
use crate::tty_loop::selector::SelectorOption;
use crate::view::TtyView;

use super::support::INDENT;

// region:    --- Types

/// The gap between a help row's name and the sentence beside it.
const HELP_GAP: &str = "  ";

/// This surface's own key bindings, as the help block lists them: the pairs the
/// composer and the loop actually answer, in reading order.
const KEY_HELP: [(&str, &str); 10] = [
    ("Enter", "run the draft, or queue it while a turn runs"),
    ("Esc", "clear the draft, or close the open block"),
    ("Up / Down", "walk the prompt history"),
    ("Ctrl-U", "kill the draft to its start"),
    ("Ctrl-K", "kill the draft to its end"),
    ("Left / Right", "move the caret"),
    ("Home / End", "jump the caret to either end"),
    ("/", "open the command palette"),
    ("Ctrl-P", "open the launcher"),
    ("Ctrl-C", "quit the session and give the terminal back"),
];

// endregion: --- Types

// region:    --- Functions

/// The `/status` panel: the identity pair, the MCP census, and the tool count,
/// one fact per row.
///
/// The panel stands in the composer's place because it takes the keyboard while it is
/// open, so `busy` is read from the line the panel displaced: a fact is not a turn, and
/// the phase the session was in when the command answered is what the row states.
pub(crate) fn view_status_block(
    facts: &SessionFacts,
    busy: bool,
    paint: &LoopPaint,
) -> Vec<String> {
    let status = facts.status();
    let phase = if busy { "busy" } else { "idle" };
    let (configured, enabled, failed) = facts.mcp();
    let identity = match status.agent() {
        Some(agent) => format!("agent: {agent} | Model: {} ({phase})", status.identity()),
        None => format!("Model: {} ({phase})", status.identity()),
    };
    let rows = vec![
        tag_row("[status]", &identity),
        ContentLine::single(
            format!("{INDENT}MCP: configured={configured} enabled={enabled} failed={failed}"),
            StyleHint::Muted,
        ),
        ContentLine::single(
            format!(
                "{INDENT}LLM-visible MCP tools: {}",
                facts.llm_visible_tools()
            ),
            StyleHint::Muted,
        ),
    ];
    rows.into_iter()
        .map(|line| line.styled_line(paint.use_color, &paint.theme))
        .collect()
}

/// The `/help` panel: every command this surface offers, then the keys it answers.
///
/// Both pools are the loop's own — the palette's rows and its key table — so the
/// help panel names nothing the surface cannot do.
pub(crate) fn view_help(commands: &[SelectorOption], paint: &LoopPaint) -> Vec<String> {
    let mut rows = Vec::with_capacity(commands.len() + KEY_HELP.len() + 2);
    rows.push(ContentLine::single(
        "[help] commands".to_string(),
        StyleHint::Muted,
    ));
    for command in commands {
        rows.push(help_row(&command.label, &command.summary));
    }
    rows.push(ContentLine::single(
        "[help] keys".to_string(),
        StyleHint::Muted,
    ));
    for (key, sentence) in KEY_HELP {
        rows.push(help_row(key, sentence));
    }
    rows.into_iter()
        .map(|line| line.styled_line(paint.use_color, &paint.theme))
        .collect()
}

// endregion: --- Functions

// region:    --- Support

/// A block's first row: the tag that names the block, then what it says.
fn tag_row(tag: &str, body: &str) -> ContentLine {
    ContentLine::from_spans(vec![
        Span::new(format!("{tag} "), StyleHint::Muted),
        Span::normal(body.to_string()),
    ])
}

/// One help row: the name, then the sentence beside it.
fn help_row(name: &str, sentence: &str) -> ContentLine {
    if sentence.is_empty() {
        return ContentLine::single(format!("{INDENT}{name}"), StyleHint::Normal);
    }
    ContentLine::from_spans(vec![
        Span::normal(format!("{INDENT}{name}{HELP_GAP}")),
        Span::new(sentence.to_string(), StyleHint::Muted),
    ])
}

// endregion: --- Support

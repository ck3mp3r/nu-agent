//! The rows a prompt draws: the queue waiting behind the running turn.
//!
//! A prompt the loop dispatches paints through the drawer: the dispatch enters the
//! drawer's item list, so the echo is the frame's own slice and no row of it is
//! composed here. What stays is the queue: a submission the running turn holds
//! back is a block above the composer, not a frame of its own.
//!
//! The footer facts are each queued prompt's own: the pair its accept knew, held
//! with the text since the line took it.

use agnt_kernel::PromptStamps;
use agnt_render::transcript::entry::FooterFacts;
use agnt_render::transcript::ir::{ContentLine, RowSurface, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::composer::ComposerModel;
use crate::view::TtyView;

use crate::transcript_view::prompt_block_rows;

// region:    --- Functions

/// The prompts queued behind the running turn, as ONE merged user-message block
/// above the framed composer.
///
/// The stack is one block, not a list of frames: a tinted padding line above the
/// text, every queued prompt's own user rows under it — a continuous `╎` rail down
/// every row, no separator between messages — and the same padding line below the
/// text. One blank row separates the block from the transcript over it, and the
/// rows wrap at the transcript's user-message width, so the stack's rail and text
/// columns are the transcript user rows' own. Each queued prompt draws the facts
/// its accept knew, so no repaint can change a row the queue already holds. A
/// queued prompt is a block inside the stack, never a frame of its own, so it
/// draws no trailing gap.
pub(crate) fn view_queued(model: &ComposerModel, columns: u16, paint: &LoopPaint) -> Vec<String> {
    if model.queue().next().is_none() {
        return Vec::new();
    }
    let mut rows = vec![String::new()];
    rows.push(padding_line(columns, paint));
    for (text, stamps) in model.queue() {
        rows.extend(prompt_block_rows(
            text,
            usize::from(columns),
            paint.use_color,
            &paint.theme,
            &footer_facts(stamps),
        ));
    }
    rows.push(padding_line(columns, paint));
    rows
}

// endregion: --- Functions

// region:    --- Support

/// The footer facts a queued prompt's stamps state, as the entry carries them.
fn footer_facts(stamps: &PromptStamps) -> FooterFacts {
    FooterFacts {
        agent: stamps.agent.clone(),
        model: stamps.model.clone(),
        timestamp_millis: stamps.millis,
    }
}

/// One padding line: the user surface across the paint width, with no text on it.
///
/// The line is cells, not words: a surface paints no cell a row does not carry, so
/// the row is written as the width it fills.
fn padding_line(columns: u16, paint: &LoopPaint) -> String {
    let mut line = ContentLine::single(" ".repeat(usize::from(columns)), StyleHint::Normal);
    line.surface = Some(RowSurface::User);
    line.styled_line(paint.use_color, &paint.theme)
}

// endregion: --- Support

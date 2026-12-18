//! The queue's merged block: one padding line above and below the text, a
//! continuous rail down every prompt row, and the blank row that separates the
//! stack from the transcript above it (`usage.md:979`).

use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::paint::display_width;
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::view_queued;

use super::support::{WIDE, bands, colored, composer, ink_of, paint, theme};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Block

/// WHEN two prompts wait behind the running turn, THEN they draw as ONE merged
/// user-message block: one blank row, a padding line, each prompt's own bled
/// margins with its row between them, and a padding line under the text.
#[test]
fn test_view_queued_merges_the_stack_into_one_block() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = composer("first");
    model.update(LoopMsg::Key(LoopKey::Enter));
    for text in ["second", "third"] {
        for ch in text.chars() {
            model.update(LoopMsg::Key(LoopKey::Char(ch)));
        }
        model.update(LoopMsg::Key(LoopKey::Enter));
    }
    let padding = " ".repeat(usize::from(WIDE));

    // -- Exec
    let queued = view_queued(model.composer(), WIDE, &paint());

    // -- Check
    assert_eq!(
        queued,
        vec![
            String::new(),
            padding.clone(),
            "╎ ".to_string(),
            "╎ second".to_string(),
            "╎ ".to_string(),
            "╎ ".to_string(),
            "╎ third".to_string(),
            "╎ ".to_string(),
            padding,
        ],
        "one block: the separator, the padding, each prompt's own box, the padding"
    );
    Ok(())
}

/// WHEN the queue is empty, THEN the block paints no row at all: an empty stack
/// must not push the frame up for a padding line over nothing.
#[test]
fn test_view_queued_paints_nothing_without_a_queue() -> Result<()> {
    // -- Setup & Fixtures
    let model = composer("first");

    // -- Exec
    let queued = view_queued(model.composer(), WIDE, &paint());

    // -- Check
    assert!(queued.is_empty(), "no queue, no block: {queued:?}");
    Ok(())
}

/// WHEN a queued prompt is wider than the user-message budget, THEN it wraps
/// there and the rail runs down every row it takes, so the stack's columns are
/// the transcript's user rows.
#[test]
fn test_view_queued_wraps_at_the_user_message_width() -> Result<()> {
    // -- Setup & Fixtures: 20 columns, less the lane's rail and right margin.
    let columns = 20;
    let mut model = composer("first");
    model.update(LoopMsg::Key(LoopKey::Enter));
    for ch in "alpha beta gamma delta epsilon".chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
    model.update(LoopMsg::Key(LoopKey::Enter));

    // -- Exec
    let queued = view_queued(model.composer(), columns, &paint());
    let prompt: Vec<&String> = queued.iter().filter(|row| row.starts_with('╎')).collect();

    // -- Check
    assert!(prompt.len() > 1, "the prompt wraps: {queued:?}");
    for row in prompt {
        assert!(
            display_width(row) <= usize::from(columns) - 2,
            "a prompt row stops inside the lane's margin: {row:?}"
        );
    }
    Ok(())
}

// endregion: --- Block

// region:    --- Footer

/// WHEN a queued prompt draws, THEN its block SHALL close with the identity pair
/// its accept knew — the pair alone, no stamp — and two paints of the same queue
/// SHALL be the same bytes: the echo reads no clock of its own.
#[test]
fn test_view_queued_draws_the_loop_identity_pair() -> Result<()> {
    // -- Setup & Fixtures: the pair the session runs as when the queue accepts.
    let mut model = composer("first");
    model.update(LoopMsg::Status(LoopStatus::new(
        "anthropic/x",
        Some("coder".to_string()),
    )));
    model.update(LoopMsg::Key(LoopKey::Enter));
    for text in ["second", "third"] {
        for ch in text.chars() {
            model.update(LoopMsg::Key(LoopKey::Char(ch)));
        }
        model.update(LoopMsg::Key(LoopKey::Enter));
    }

    // -- Exec
    let first = view_queued(model.composer(), WIDE, &paint());
    let second = view_queued(model.composer(), WIDE, &paint());

    // -- Check: one footer row per queued prompt, and no row moves on a repaint.
    assert_eq!(first, second, "a repaint changes no row: {first:?}");
    let footers: Vec<&String> = first
        .iter()
        .filter(|row| row.ends_with("coder · anthropic/x"))
        .collect();
    assert_eq!(
        footers.len(),
        2,
        "each queued prompt closes with the pair: {first:?}"
    );
    for footer in footers {
        assert_eq!(
            footer.matches(" · ").count(),
            1,
            "the echo stamps nothing of its own: {footer:?}"
        );
    }
    Ok(())
}

// endregion: --- Footer

// region:    --- Ink

/// WHEN the block paints with colours on, THEN its padding lines carry the user
/// surface the transcript's user rows carry.
#[test]
fn test_ink_queued_padding_lines_carry_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = composer("first");
    model.update(LoopMsg::Key(LoopKey::Enter));
    for ch in "second".chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
    model.update(LoopMsg::Key(LoopKey::Enter));
    let theme = theme();

    // -- Exec
    let queued = view_queued(model.composer(), WIDE, &colored());

    // -- Check
    let padding = queued.get(1).ok_or("the padding line above the text")?;
    assert_eq!(
        bands(padding),
        vec![ink_of(theme.user_surface)],
        "the padding line carries the user surface: {padding:?}"
    );
    let below = queued.last().ok_or("the padding line below the text")?;
    assert_eq!(
        bands(below),
        vec![ink_of(theme.user_surface)],
        "the block closes on the same padding line: {below:?}"
    );
    Ok(())
}

// endregion: --- Ink

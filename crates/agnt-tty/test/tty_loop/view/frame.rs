use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::paint::{block_rows, display_width};
use crate::tty_loop::view::{view_boot_banner, view_composer_frame};

use super::support::{WIDE, composer, framed, inner, multiline, paint};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The paint width the cap's goldens use: ten columns leave the draft six cells to
/// wrap in, so a handful of words is already more rows than the frame draws.
const NARROW: u16 = 10;

/// WHEN the composer paints with the caret at the end, THEN the frame draws the
/// rounded border, the mode indicator column, and the draft with the caret after
/// its last character.
#[test]
fn test_view_composer_frame_draws_the_caret_at_the_end() -> Result<()> {
    // -- Setup & Fixtures
    let model = composer("hello");
    let columns = usize::from(WIDE);

    // -- Exec
    let block = view_composer_frame(model.composer(), WIDE, &paint());

    // -- Check
    assert_eq!(block, framed(columns, &[inner("❯ hello▏", columns)]));
    Ok(())
}

/// WHEN the caret sits inside the draft, THEN it is drawn where the next character
/// will land.
#[test]
fn test_view_composer_frame_draws_the_caret_in_place() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = composer("hello");
    model.update(LoopMsg::Key(LoopKey::Left));
    model.update(LoopMsg::Key(LoopKey::Left));
    let columns = usize::from(WIDE);

    // -- Exec
    let block = view_composer_frame(model.composer(), WIDE, &paint());

    // -- Check
    assert_eq!(block, framed(columns, &[inner("❯ hel▏lo", columns)]));
    Ok(())
}

/// WHEN a prompt is queued, THEN the frame stays the line the user types into and
/// carries no queue count of its own: the stack draws above it (`usage.md:979`).
#[test]
fn test_view_composer_frame_carries_no_queue_count() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = composer("first");
    model.update(LoopMsg::Key(LoopKey::Enter));
    for ch in "second".chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
    model.update(LoopMsg::Key(LoopKey::Enter));
    let columns = usize::from(WIDE);

    // -- Exec
    let block = view_composer_frame(model.composer(), WIDE, &paint());

    // -- Check
    assert_eq!(
        block,
        framed(columns, &[inner("❯ ▏", columns)]),
        "the frame is the line the user types into, and nothing else"
    );
    Ok(())
}

/// WHEN the draft is longer than the frame's inner width, THEN it wraps there
/// instead of running off it, and every row keeps the indicator's indent.
#[test]
fn test_view_composer_frame_wraps_inside_the_border() -> Result<()> {
    // -- Setup & Fixtures
    let model = composer("abcdefgh");
    let rows = [
        "❯ ab".to_string(),
        "  cd".to_string(),
        "  ef".to_string(),
        "  gh".to_string(),
        "  ▏ ".to_string(),
    ];

    // -- Exec
    let block = view_composer_frame(model.composer(), 6, &paint());

    // -- Check
    assert_eq!(block, framed(6, &rows));
    for row in block.lines() {
        assert_eq!(
            display_width(row),
            6,
            "a frame row is exactly the paint width: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the draft soft-wraps, THEN it breaks at a word boundary instead of
/// mid-word, and no row runs past the frame's inner width (`usage.md:959`).
#[test]
fn test_view_composer_frame_wraps_at_word_boundaries() -> Result<()> {
    // -- Setup & Fixtures: 12 columns leave the draft 8 cells to wrap in.
    let model = composer("alpha beta gamma");
    let rows = [
        inner("❯ alpha", 12),
        inner("  beta", 12),
        inner("  gamma▏", 12),
    ];

    // -- Exec
    let block = view_composer_frame(model.composer(), 12, &paint());

    // -- Check
    assert_eq!(block, framed(12, &rows));
    Ok(())
}

/// WHEN the draft holds a newline, THEN every logical line takes its own frame
/// row and the caret keeps its place across them (`usage.md:976`).
#[test]
fn test_view_composer_frame_draws_a_newline_as_its_own_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = composer("one");
    model.update(LoopMsg::Key(LoopKey::AltEnter));
    for ch in "two".chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
    let columns = usize::from(WIDE);
    let rows = [inner("❯ one", columns), inner("  two▏", columns)];

    // -- Exec
    let block = view_composer_frame(model.composer(), WIDE, &paint());

    // -- Check
    assert_eq!(block, framed(columns, &rows));
    Ok(())
}

/// WHEN the wrapped draft takes more than six rows, THEN the frame draws exactly six
/// content rows, and the last of them is the caret's own row (`usage.md:959`).
#[test]
fn test_view_composer_frame_caps_the_draft_at_six_rows() -> Result<()> {
    // -- Setup & Fixtures: eight lines, and a box that shows the last six.
    let model = multiline(&[
        "one", "two", "three", "four", "five", "six", "seven", "eight",
    ]);
    let columns = usize::from(NARROW);
    let rows = [
        inner("❯ three", columns),
        inner("  four", columns),
        inner("  five", columns),
        inner("  six", columns),
        inner("  seven", columns),
        inner("  eight▏", columns),
    ];

    // -- Exec
    let block = view_composer_frame(model.composer(), NARROW, &paint());

    // -- Check
    assert_eq!(
        block,
        framed(columns, &rows),
        "the cap counts rows, not lines"
    );
    assert_eq!(
        block_rows(&block, NARROW),
        8,
        "six content rows between the two border rows"
    );
    for row in block.lines() {
        assert_eq!(
            display_width(row),
            columns,
            "a frame row is exactly the paint width: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the caret walks back to the draft's start, THEN the window scrolls with it
/// and the six rows drawn are the draft's first six (`usage.md:959`).
#[test]
fn test_view_composer_frame_scrolls_up_to_the_caret() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = multiline(&[
        "one", "two", "three", "four", "five", "six", "seven", "eight",
    ]);
    model.update(LoopMsg::Key(LoopKey::Home));
    let columns = usize::from(NARROW);
    let rows = [
        inner("❯ ▏one", columns),
        inner("  two", columns),
        inner("  three", columns),
        inner("  four", columns),
        inner("  five", columns),
        inner("  six", columns),
    ];

    // -- Exec
    let block = view_composer_frame(model.composer(), NARROW, &paint());

    // -- Check
    assert_eq!(block, framed(columns, &rows));
    Ok(())
}

/// WHEN the draft is no taller than the box, THEN the caret walks the visible rows
/// without moving the window: the six rows drawn stay the draft's own six
/// (`usage.md:959`).
#[test]
fn test_view_composer_frame_holds_the_window_while_the_caret_walks_inside_it() -> Result<()> {
    // -- Setup & Fixtures: six lines fill the box exactly.
    let mut model = multiline(&["one", "two", "three", "four", "five", "six"]);
    let columns = usize::from(NARROW);
    let at_end = [
        inner("❯ one", columns),
        inner("  two", columns),
        inner("  three", columns),
        inner("  four", columns),
        inner("  five", columns),
        inner("  six▏", columns),
    ];
    let mut walked = at_end.clone();
    walked[0] = inner("❯ ▏one", columns);
    walked[5] = inner("  six", columns);

    // -- Exec
    let end = view_composer_frame(model.composer(), NARROW, &paint());
    model.update(LoopMsg::Key(LoopKey::Home));
    let start = view_composer_frame(model.composer(), NARROW, &paint());

    // -- Check
    assert_eq!(end, framed(columns, &at_end));
    assert_eq!(
        start,
        framed(columns, &walked),
        "the window is the same six rows at both ends of the draft"
    );
    Ok(())
}

/// WHEN one logical line wraps past six rows on its own, THEN the window caps it the
/// same way: the cap counts wrapped rows, not newlines (`usage.md:959`).
#[test]
fn test_view_composer_frame_caps_one_wrapped_line() -> Result<()> {
    // -- Setup & Fixtures: forty cells of one word, six cells to the row.
    let model = composer("abcdefghijklmnopqrstuvwxyzabcdefghijklmn");
    let columns = usize::from(NARROW);
    let rows = [
        inner("❯ ghijkl", columns),
        inner("  mnopqr", columns),
        inner("  stuvwx", columns),
        inner("  yzabcd", columns),
        inner("  efghij", columns),
        inner("  klmn▏", columns),
    ];

    // -- Exec
    let block = view_composer_frame(model.composer(), NARROW, &paint());

    // -- Check
    assert_eq!(block, framed(columns, &rows));
    Ok(())
}

/// WHEN the caret walks the whole draft, THEN the window follows it: the caret is
/// drawn on one of the six content rows at every step, and the box never grows past
/// them (`usage.md:959`).
#[test]
fn test_view_composer_frame_keeps_the_caret_inside_the_window() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = multiline(&[
        "one", "two", "three", "four", "five", "six", "seven", "eight",
    ]);
    let steps = model.composer().draft().chars().count();

    // -- Exec & Check
    for _ in 0..=steps {
        let block = view_composer_frame(model.composer(), NARROW, &paint());
        let content: Vec<&str> = block
            .lines()
            .skip(1)
            .take_while(|row| !row.starts_with('╰'))
            .collect();
        assert_eq!(
            content.len(),
            6,
            "the box keeps six rows at every caret position: {block:?}"
        );
        assert!(
            content.iter().any(|row| row.contains('▏')),
            "the caret stays inside the window: {block:?}"
        );
        model.update(LoopMsg::Key(LoopKey::Left));
    }
    Ok(())
}

/// WHEN the draft shrinks below six rows, THEN the frame shrinks with it
/// (`usage.md:959`).
#[test]
fn test_view_composer_frame_shrinks_with_the_draft() -> Result<()> {
    // -- Setup & Fixtures: eight lines walked back to five.
    let mut model = multiline(&[
        "one", "two", "three", "four", "five", "six", "seven", "eight",
    ]);
    for _ in 0..16 {
        model.update(LoopMsg::Key(LoopKey::Backspace));
    }
    let columns = usize::from(NARROW);
    let rows = [
        inner("❯ one", columns),
        inner("  two", columns),
        inner("  three", columns),
        inner("  four", columns),
        inner("  five▏", columns),
    ];

    // -- Exec
    let block = view_composer_frame(model.composer(), NARROW, &paint());

    // -- Check
    assert_eq!(block, framed(columns, &rows));
    Ok(())
}

/// WHEN the boot banner paints, THEN its rows are centered in the columns the pane gives
/// its content and every one of them opens on the pane's own side margin.
#[test]
fn test_view_banner_centers_every_row() -> Result<()> {
    // -- Setup & Fixtures
    let columns = 10;
    let content = crate::transcript_view::content_columns(columns);
    let margin = agnt_render::layout::pane_side_margin(columns);

    // -- Exec
    let block = view_boot_banner("ab\nabcd", columns, &paint());

    // -- Check: every row is the content width, led by the margin, and the logo sits
    // centered in the content columns.
    let rows: Vec<&str> = block.split('\n').collect();
    assert_eq!(rows.len(), 3, "two logo rows and the blank: {block:?}");
    for (index, text) in ["ab", "abcd"].iter().enumerate() {
        let row = rows.get(index).copied().unwrap_or_default();
        assert_eq!(
            row.trim(),
            *text,
            "row {index} is the logo's own: {block:?}"
        );
        assert_eq!(
            row.chars().count(),
            usize::from(margin + content),
            "row {index} is the content width, led by the margin: {block:?}"
        );
    }
    assert_eq!(
        block
            .lines()
            .next()
            .map(|row| row.len() - row.trim_start().len()),
        Some(usize::from(margin) + (usize::from(content) - 2) / 2),
        "the first row is centered in the content columns: {block:?}"
    );
    Ok(())
}

/// WHEN the boot banner paints, THEN its block SHALL close on one blank row of the
/// content width: the first transcript row stands clear of the logo, and the plan
/// owes no row for the gap.
#[test]
fn test_view_banner_closes_on_one_blank_row() -> Result<()> {
    // -- Setup & Fixtures
    let columns = 10;
    let content = usize::from(crate::transcript_view::content_columns(columns));
    let margin = usize::from(agnt_render::layout::pane_side_margin(columns));

    // -- Exec
    let block = view_boot_banner("ab\nabcd", columns, &paint());

    // -- Check
    let rows: Vec<&str> = block.split('\n').collect();
    assert_eq!(rows.len(), 3, "two logo rows and the blank: {block:?}");
    assert_eq!(
        rows.get(1).map(|row| row.trim()),
        Some("abcd"),
        "the logo's last row: {block:?}"
    );
    assert_eq!(
        rows.get(2).map(|row| row.trim()),
        Some(""),
        "the blank row says nothing: {block:?}"
    );
    assert_eq!(
        rows.get(2).map(|row| row.len()),
        Some(margin + content),
        "the blank row is the content width, led by the margin: {block:?}"
    );
    Ok(())
}

/// WHEN the banner is wider than the columns the pane gives it, THEN its rows are cut
/// there: a centered row that wrapped would not be the logo.
#[test]
fn test_view_banner_cuts_a_row_wider_than_the_terminal() -> Result<()> {
    // -- Setup & Fixtures
    let columns = 4;
    let content = usize::from(crate::transcript_view::content_columns(columns));

    // -- Exec
    let block = view_boot_banner("abcdefgh", columns, &paint());

    // -- Check
    assert_eq!(block, format!("ab\n{}", " ".repeat(content)));
    Ok(())
}

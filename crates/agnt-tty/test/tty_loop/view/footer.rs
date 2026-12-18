use crate::tty_loop::paint::display_width;
use crate::tty_loop::status::{Deferred, LoopStatus, StatusNote};
use crate::tty_loop::view::{view_message, view_quit_hint, view_status};

use super::support::{WIDE, footer_status, paint, usage};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the mode named the identity pair, THEN the footer draws the idle indicator
/// and the pair the session runs as, with the tail it has spent so far.
#[test]
fn test_view_status_draws_the_idle_identity_pair() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "○ reviewer ┃ anthropic/x ┃ 0");
    Ok(())
}

/// WHEN a first Ctrl-C armed the quit confirmation, THEN the status line's place
/// carries the confirming press's words.
#[test]
fn test_view_quit_hint_says_a_second_press_quits() -> Result<()> {
    // -- Exec
    let row = view_quit_hint(true, WIDE, &paint());

    // -- Check
    assert_eq!(row.as_deref(), Some("Ctrl-C again to quit"));
    Ok(())
}

/// WHEN no arm is live, THEN no hint row is drawn: a blank row would push the frame
/// up for nothing.
#[test]
fn test_view_quit_hint_draws_nothing_without_an_arm() -> Result<()> {
    // -- Exec
    let row = view_quit_hint(false, WIDE, &paint());

    // -- Check
    assert!(row.is_none(), "an unarmed loop has no hint to draw");
    Ok(())
}

/// WHEN the terminal is narrower than the hint, THEN it is cut at the paint width:
/// the hint is one row, never two.
#[test]
fn test_view_quit_hint_is_one_row_at_any_width() -> Result<()> {
    // -- Exec
    let row = view_quit_hint(true, 8, &paint()).ok_or("a row")?;

    // -- Check
    assert_eq!(row, "Ctrl-C a");
    assert!(display_width(&row) <= 8, "cut at the paint width: {row:?}");
    Ok(())
}

/// WHEN a first Esc armed the cancel, THEN the transient line invites the press that
/// confirms it, in the TUI's spelling.
#[test]
fn test_view_message_invites_the_press_that_cancels() -> Result<()> {
    // -- Exec
    let row = view_message(&StatusNote::CancelArmed, WIDE, &paint());

    // -- Check
    assert_eq!(row, "Esc again to cancel");
    Ok(())
}

/// WHEN the turn was asked to stop, THEN the transient line names the stop the way
/// the status bar does.
#[test]
fn test_view_message_names_the_stop() -> Result<()> {
    // -- Exec
    let row = view_message(&StatusNote::TurnStopped, WIDE, &paint());

    // -- Check
    assert_eq!(row, "Turn stopped");
    Ok(())
}

/// WHEN a warning marks the status line, THEN the row is the runtime's own sentence:
/// the end that narrated it is the end that knows what it says.
#[test]
fn test_view_message_states_a_warning_in_the_narrations_words() -> Result<()> {
    // -- Setup & Fixtures
    let note = StatusNote::Warning("nothing to compact".to_string());

    // -- Exec
    let row = view_message(&note, WIDE, &paint());

    // -- Check
    assert_eq!(row, "nothing to compact");
    Ok(())
}

/// WHEN a submission waits for the running turn, THEN the row names what waits in the
/// orchestrator's own sentence: the two surfaces that can report a wait report the same
/// one.
#[test]
fn test_view_message_names_the_deferred_apply() -> Result<()> {
    // -- Exec & Check
    for (deferred, expected) in [
        (
            Deferred::New,
            "/new applies after the current turn finishes",
        ),
        (
            Deferred::Model,
            "model switch applies after the current turn finishes",
        ),
        (
            Deferred::Agent,
            "agent switch applies after the current turn finishes",
        ),
    ] {
        let row = view_message(&StatusNote::Deferred(deferred), WIDE, &paint());
        assert_eq!(row, expected, "{deferred:?} names its own wait");
    }
    Ok(())
}

/// WHEN a press found the turn already settled, THEN the transient line answers it
/// instead of leaving the press unanswered.
#[test]
fn test_view_message_answers_a_press_that_found_nothing_left() -> Result<()> {
    // -- Exec
    let row = view_message(&StatusNote::TurnFinished, WIDE, &paint());

    // -- Check
    assert_eq!(row, "turn already finished — nothing to cancel");
    Ok(())
}

/// WHEN the terminal is narrower than a message, THEN it is cut at the paint width:
/// a message is one row, never two.
#[test]
fn test_view_message_is_one_row_at_any_width() -> Result<()> {
    // -- Exec
    let row = view_message(&StatusNote::CancelArmed, 8, &paint());

    // -- Check
    assert_eq!(row, "Esc agai");
    assert!(display_width(&row) <= 8, "cut at the paint width: {row:?}");
    Ok(())
}

/// WHEN the footer draws the identity pair and the usage tail, THEN its separator
/// bytes are the TUI's left one-liner's: the glyph touches the persona, and one
/// ` ┃ ` joins each pair of segments — never one between the glyph and the pair.
#[test]
fn test_view_status_left_separators_are_the_tui_footers() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();
    let left = "○ reviewer ┃ anthropic/x ┃ 1.2k (12%) · 40 thinking · $0.012";

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());
    let line = rows.join("\n");

    // -- Check
    let head = line.split('\u{e725}').next().ok_or("a left end")?;
    assert_eq!(head.trim_end(), left, "the left end's bytes: {line:?}");
    assert_eq!(
        left.split('┃').collect::<Vec<_>>(),
        vec![
            "○ reviewer ",
            " anthropic/x ",
            " 1.2k (12%) · 40 thinking · $0.012"
        ]
    );
    Ok(())
}

/// WHEN a turn runs, THEN the footer says so with the busy glyph and no place of its
/// own spent on a phase word: the glyph is the phase.
#[test]
fn test_view_status_draws_the_busy_phase() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    let rows = view_status(&status, Some(0), WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "◐ anthropic/x ┃ 0");
    Ok(())
}

/// WHEN no identity pair was handed yet, THEN no status line is painted: a line
/// naming nothing would push the frame up for a blank row.
#[test]
fn test_view_status_paints_nothing_without_facts() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::default();

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert!(rows.is_empty(), "a status without facts draws nothing");
    Ok(())
}

/// WHEN the terminal is narrower than the status line, THEN every row it draws is cut
/// at the paint width: no footer row is wider than the pane.
#[test]
fn test_view_status_is_one_row_at_any_width() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/claude-sonnet-4", Some("reviewer".to_string()));

    // -- Exec
    let rows = view_status(&status, None, 20, &paint());
    let line = rows.join("\n");

    // -- Check
    assert_eq!(display_width(&line), 20, "cut at the paint width: {line:?}");
    Ok(())
}

/// WHEN a call settled with usage and a price, THEN the tail carries the tokens, the
/// share of the known window, the reasoning count, and the money.
#[test]
fn test_view_status_paints_the_usage_tail() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(
        rows.join("\n"),
        format!(
            "○ reviewer ┃ anthropic/x ┃ 1.2k (12%) · 40 thinking · $0.012{}\u{e725} main ┃ ~/proj",
            " ".repeat(5)
        )
    );
    Ok(())
}

/// WHEN no call carried a price, THEN the tail draws no money segment: the footer
/// reports what the runtime priced and invents nothing.
#[test]
fn test_view_status_draws_no_money_for_an_unpriced_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None).with_context_window(Some(10_000));
    status.fold_usage(&usage(Some(1_200), None, None, false));

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "○ anthropic/x ┃ 1.2k (12%)");
    Ok(())
}

/// WHEN a session reported no window, THEN the tail draws the count alone: a share
/// nobody can divide by is no share.
#[test]
fn test_view_status_draws_no_share_without_a_window() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);
    status.fold_usage(&usage(Some(1_200), None, None, false));

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "○ anthropic/x ┃ 1.2k");
    Ok(())
}

/// WHEN a call was not fully priced, THEN the money is marked a lower bound: the
/// sum says what it does not cover.
#[test]
fn test_view_status_marks_a_partial_price_a_lower_bound() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);
    status.fold_usage(&usage(Some(10), None, Some(1.5), false));

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());
    let line = rows.join("\n");

    // -- Check
    assert!(line.contains("$1.50"), "the sum is drawn: {line:?}");
    Ok(())
}

/// WHEN the terminal is narrower than the left end, THEN the usage tail holds and
/// the identity pair is cut: the tail is reserved first, so the row keeps the numbers
/// the session is judged by.
#[test]
fn test_view_status_keeps_the_tail_and_cuts_the_identity_pair() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();

    // -- Exec
    let rows = view_status(&status, None, 40, &paint());
    let line = rows.first().ok_or("a line")?;

    // -- Check
    assert_eq!(
        display_width(line),
        40,
        "one row at the paint width: {line:?}"
    );
    assert!(
        line.starts_with("○ "),
        "the indicator holds the row's head: {line:?}"
    );
    assert!(
        line.contains("1.2k (12%)"),
        "the tail's counters hold the row: {line:?}"
    );
    assert!(
        !line.contains("$0.012"),
        "the money is the tail's last part and the row's first loss"
    );
    Ok(())
}

/// WHEN no branch and no path were reported, THEN neither segment is drawn: an absent
/// fact takes no row and no placeholder.
#[test]
fn test_view_status_draws_no_ends_without_a_location() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "○ anthropic/x ┃ 0");
    Ok(())
}

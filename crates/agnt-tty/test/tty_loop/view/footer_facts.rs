//! The footer's facts, pinned: the spinner's cycle, the tail a session that has spent
//! nothing still draws, the persona's icon on the agent's label, and the ink the idle
//! mark wears — the same theme slot the TUI's `status_done` reads.

use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::view_status;

use super::support::{WIDE, colored, inks, paint, usage};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a turn runs, THEN the footer's spinner steps through `◐◓◑◒` once per 150 ms,
/// and the rest of the row holds its bytes from frame to frame.
#[test]
fn test_view_status_cycles_the_busy_spinner_at_the_tui_cadence() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()))
        .with_context_window(Some(10_000));
    status.fold_usage(&usage(Some(1_200), Some(40), Some(0.0124), true));
    let rest = " reviewer ┃ anthropic/x ┃ 1.2k (12%) · 40 thinking · $0.012";

    // -- Exec & Check
    for (millis, glyph) in [(0u128, "◐"), (150, "◓"), (300, "◑"), (450, "◒"), (600, "◐")]
    {
        let rows = view_status(&status, Some(millis), WIDE, &paint());
        let row = rows.first().ok_or("a line")?;
        let lead = row.strip_prefix(glyph).ok_or("the busy glyph leads")?;
        assert_eq!(
            lead.trim_end_matches(' '),
            rest,
            "only the glyph moves at {millis} ms: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the session is idle, THEN the footer's indicator is the idle glyph — one
/// frame, never a spinner step.
#[test]
fn test_view_status_draws_the_idle_glyph_when_nothing_runs() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert!(
        rows.join("\n").starts_with("○ "),
        "the idle mark leads the row: {rows:?}"
    );
    Ok(())
}

/// WHEN no call has settled yet, THEN the usage tail reads `0` — or `0 (pct)` when the
/// window is known — and is never dropped: the TUI paints the same zero.
#[test]
fn test_view_status_draws_the_zero_tail_before_the_first_settle() -> Result<()> {
    // -- Setup & Fixtures
    let bare = LoopStatus::new("anthropic/x", None);
    let windowed = bare.clone().with_context_window(Some(10_000));

    // -- Exec & Check
    assert_eq!(
        view_status(&bare, None, WIDE, &paint()).join("\n"),
        "○ anthropic/x ┃ 0",
        "a session that has spent nothing still draws its tail"
    );
    assert_eq!(
        view_status(&windowed, None, WIDE, &paint()).join("\n"),
        "○ anthropic/x ┃ 0 (0%)",
        "the known window's share of nothing is zero"
    );
    Ok(())
}

/// WHEN a call settles after an empty tail, THEN the count replaces the zero: the tail
/// is one fact, drawn either way.
#[test]
fn test_view_status_moves_the_zero_tail_to_the_newest_count() -> Result<()> {
    // -- Setup & Fixtures
    let mut status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    status.fold_usage(&usage(Some(900), None, None, false));

    // -- Check
    assert_eq!(
        view_status(&status, None, WIDE, &paint()).join("\n"),
        "○ anthropic/x ┃ 900"
    );
    Ok(())
}

/// WHEN the session runs as a persona that names an icon, THEN the agent segment reads
/// `{agent} {icon}`, byte for byte as the TUI's does.
#[test]
fn test_view_status_pairs_the_persona_icon_with_the_agent_label() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()))
        .with_persona_icon(Some("🧠".to_string()));

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "○ reviewer 🧠 ┃ anthropic/x ┃ 0");
    Ok(())
}

/// WHEN the session runs as a persona that names no icon, THEN the agent segment is the
/// bare identity: no placeholder stands where an icon would.
#[test]
fn test_view_status_draws_no_icon_placeholder_without_one() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.join("\n"), "○ reviewer ┃ anthropic/x ┃ 0");
    Ok(())
}

/// WHEN the idle glyph renders, THEN its colour bytes are the theme's success slot —
/// the same slot the TUI's `status_done` reads, so the two surfaces paint one mark.
#[test]
fn test_view_status_idle_glyph_wears_the_tui_done_slot() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", None);

    // -- Exec
    let rows = view_status(&status, None, WIDE, &colored());
    let row = rows.first().ok_or("a line")?;
    let glyph_ink = inks(row).first().cloned().ok_or("an inked glyph")?;

    // -- Check
    // Catppuccin Mocha green: the palette's success slot, which is the colour
    // the TUI's `status_done` is built from.
    assert_eq!(glyph_ink, "166;227;161", "the idle mark's ink: {row:?}");
    Ok(())
}

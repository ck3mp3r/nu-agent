//! The chrome's margin, measured on the TTY's own pane: every block the surface draws
//! keeps the shared side margin, and the blocks drawn inside the pane also keep the columns
//! it reserves on their right.
//!
//! This is the second half of the chrome-layout parity instrument. The first half is
//! `agnt-tui`'s `chrome_margin`, which paints the same chrome states at the same width and
//! asserts the same numbers. Both halves derive the numbers from [`agnt_render::layout`], so
//! the two surfaces are held to one value by construction; the TTY's chrome views are
//! crate-private, so no single test reads both.
//!
//! The block set is the chrome the user reads: the status footer, the render-stats band, the
//! composer frame, the gate card, the boot banner, and a served help panel. Colour is the
//! ink oracle's (`view::ink`), and a resize's reflow past one pane height is the paint's;
//! neither is covered here.

use agnt_render::layout::{pane_columns, pane_side_margin};
use unicode_width::UnicodeWidthStr;

use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::view::{view_boot_banner, view_live_block};

use super::support::{NOW, footer_status, paint};
use crate::tty_loop::test::support::gate_ask;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The terminal width the fixture paints at: the TUI half's own, so both surfaces measure
/// the same columns.
const COLUMNS: u16 = 60;

/// The narrow pane the floor fixture paints at: narrower than the margin's floor, so the
/// surface folds the margin.
const BELOW_FLOOR: u16 = 6;

/// The column the status block keeps inside the pane's own edge.
const STATUS_INNER_INSET: u16 = 1;

/// The rows the live block composes at `columns`.
fn live_rows(model: &LoopModel, columns: u16) -> Vec<String> {
    view_live_block(model, columns, &paint(), NOW)
        .split('\n')
        .map(str::to_string)
        .collect()
}

/// A model at `columns` holding the session's identity, its location, one priced call, and
/// `text` typed into the draft.
fn model_at(columns: u16, text: &str) -> LoopModel {
    let mut model = LoopModel::new(columns, PickerPools::default());
    model.update(LoopMsg::Status(footer_status()));
    for ch in text.chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
    model
}

/// The columns the status block and the band draw in.
fn content_columns(columns: u16) -> usize {
    usize::from(pane_columns(columns)) - 2 * usize::from(STATUS_INNER_INSET)
}

/// The columns `row` leaves blank on its left.
fn leading_blanks(row: &str) -> usize {
    row.chars().take_while(|ch| *ch == ' ').count()
}

/// The columns `row` leaves blank on its right, measured against the pane's width.
fn right_blanks(row: &str, columns: u16) -> usize {
    usize::from(columns).saturating_sub(row.trim_end().width())
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN the footer paints, THEN its row SHALL open on the pane's margin and on the column
/// the status block keeps inside it, and SHALL stop inside the same edge.
#[test]
fn test_chrome_margin_tty_footer_keeps_the_pane_margin() -> Result<()> {
    // -- Setup & Fixtures
    let model = model_at(COLUMNS, "");
    let lead = usize::from(pane_side_margin(COLUMNS) + STATUS_INNER_INSET);

    // -- Exec
    let rows = live_rows(&model, COLUMNS);
    let footer = rows
        .iter()
        .find(|row| row.contains("anthropic/x"))
        .ok_or_else(|| format!("the footer paints: {rows:?}"))?;

    // -- Check
    assert_eq!(
        leading_blanks(footer),
        lead,
        "the footer opens on the composer's own text column: {footer:?}"
    );
    assert!(
        footer.trim().width() <= lead + content_columns(COLUMNS),
        "the footer stops inside the pane's own right edge: {footer:?}"
    );
    Ok(())
}

/// WHEN the render-stats band is on, THEN its rows SHALL be right-aligned inside the
/// status block's own columns and SHALL keep the pane's margin on the right.
#[test]
fn test_chrome_margin_tty_stats_band_stops_inside_the_margin() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_at(COLUMNS, "");
    model.update(LoopMsg::ToggleStats);
    let lead = usize::from(pane_side_margin(COLUMNS) + STATUS_INNER_INSET);

    // -- Exec
    let rows = live_rows(&model, COLUMNS);
    let band = rows
        .iter()
        .find(|row| row.contains("entries still growing"))
        .ok_or_else(|| format!("the band's legend paints: {rows:?}"))?;

    // -- Check
    assert_eq!(
        right_blanks(band, COLUMNS),
        lead,
        "the band keeps the pane's margin and the block's column on its right: {band:?}"
    );
    assert!(
        leading_blanks(band) > lead,
        "the band is right-aligned inside the status block: {band:?}"
    );
    Ok(())
}

/// WHEN the composer stands in its place, THEN its frame SHALL span the columns between
/// the pane's margins exactly: the shared margin blank beside each side.
#[test]
fn test_chrome_margin_tty_composer_frame_spans_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let model = model_at(COLUMNS, "hello");
    let margin = usize::from(pane_side_margin(COLUMNS));
    let pane = usize::from(pane_columns(COLUMNS));

    // -- Exec
    let rows = live_rows(&model, COLUMNS);
    let frames: Vec<&String> = rows
        .iter()
        .filter(|row| {
            row.contains('\u{256d}') || row.contains('\u{2570}') || row.contains('\u{2502}')
        })
        .collect();

    // -- Check: every frame row stands on the pane's first column and stops one column
    // short of its last, so a frame is exactly the pane's width.
    assert!(!frames.is_empty(), "the frame paints: {rows:?}");
    for row in frames {
        assert_eq!(
            leading_blanks(row),
            margin,
            "a frame row opens on the pane's margin: {row:?}"
        );
        assert_eq!(
            right_blanks(row, COLUMNS),
            margin,
            "a frame row stops inside the pane's right edge: {row:?}"
        );
        assert_eq!(
            row.trim().width(),
            pane,
            "a frame row is the pane's width: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the gate's card takes the composer's place, THEN its card SHALL stand on the same
/// columns the composer's frame does, and SHALL close on the same width.
#[test]
fn test_chrome_margin_tty_gate_card_spans_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_at(COLUMNS, "draft");
    model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));
    let margin = usize::from(pane_side_margin(COLUMNS));

    // -- Exec
    let rows = live_rows(&model, COLUMNS);
    let card: Vec<&String> = rows
        .iter()
        .filter(|row| {
            row.contains('\u{256d}') || row.contains('\u{2570}') || row.contains("allow once")
        })
        .collect();

    // -- Check
    assert!(
        card.iter().any(|row| row.contains("allow once")),
        "the card carries the ask's keys: {rows:?}"
    );
    for row in card {
        assert_eq!(
            leading_blanks(row),
            margin,
            "a card row opens where the composer's frame opens: {row:?}"
        );
        assert_eq!(
            right_blanks(row, COLUMNS),
            margin,
            "a card row stops where the composer's frame stops: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the session opens, THEN the boot banner SHALL be centered inside the columns the
/// pane gives its content, and SHALL keep the pane's margin on both sides.
#[test]
fn test_chrome_margin_tty_banner_centers_inside_the_margin() -> Result<()> {
    // -- Setup & Fixtures
    let logo = agnt_render::transcript::entry::STARTUP_LOGOS
        .first()
        .ok_or("the pool holds a logo")?;
    let line = logo.lines().next().ok_or("the logo has rows")?.trim();

    // -- Exec
    let block = view_boot_banner(logo, COLUMNS, &paint());
    let banner = block
        .split('\n')
        .find(|row| row.contains(line))
        .ok_or_else(|| format!("the banner paints its first row: {block:?}"))?;

    // -- Check: the row stands inside the pane's margin on both sides, as the TUI's banner
    // does. The block is centered in the columns it was given (`view_banner`'s own golden
    // pins that); the exact centre offset is the transcript pane's rule there.
    let span = banner.trim().width();
    let lead = leading_blanks(banner);
    assert!(
        lead > usize::from(pane_side_margin(COLUMNS)),
        "the banner row stands inside the pane's margin: {banner:?}"
    );
    assert!(
        lead + span <= content_columns(COLUMNS) + usize::from(pane_side_margin(COLUMNS)),
        "the banner row stops inside the content columns: {banner:?}"
    );
    Ok(())
}

/// WHEN a served panel takes the composer's place, THEN its rows SHALL stand inside the
/// pane's own margin, as the TUI's popup stands inside it.
#[test]
fn test_chrome_margin_tty_panel_stands_inside_the_margin() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_at(COLUMNS, "");
    model.update(LoopMsg::Help);
    let margin = usize::from(pane_side_margin(COLUMNS));

    // -- Exec
    let rows = live_rows(&model, COLUMNS);
    let panel: Vec<&String> = rows.iter().filter(|row| row.contains("[help]")).collect();

    // -- Check
    assert!(!panel.is_empty(), "the panel paints its head: {rows:?}");
    for row in panel {
        assert_eq!(
            leading_blanks(row),
            margin,
            "a panel row opens on the pane's margin: {row:?}"
        );
        assert!(
            row.trim().width() <= content_columns(COLUMNS),
            "a panel row stops inside the pane's right edge: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the pane is narrower than the margin's floor, THEN the margin SHALL fold and the
/// composer's frame SHALL take every column the terminal gives.
#[test]
fn test_chrome_margin_tty_drops_the_margin_below_the_floor() -> Result<()> {
    // -- Setup & Fixtures
    let model = model_at(BELOW_FLOOR, "hi");

    // -- Exec
    let rows = live_rows(&model, BELOW_FLOOR);
    let frame = rows
        .iter()
        .find(|row| row.contains('\u{256d}'))
        .ok_or_else(|| format!("the frame paints: {rows:?}"))?;

    // -- Check
    assert_eq!(
        pane_side_margin(BELOW_FLOOR),
        0,
        "the fixture is narrower than the floor"
    );
    assert_eq!(
        leading_blanks(frame),
        0,
        "the frame opens on the terminal's first column: {frame:?}"
    );
    assert_eq!(
        frame.trim().width(),
        usize::from(BELOW_FLOOR),
        "the frame takes the whole pane: {frame:?}"
    );
    Ok(())
}

// endregion: --- Drivers

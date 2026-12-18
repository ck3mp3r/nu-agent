//! The chrome's margin, measured on the TUI's own pane: every block the surface draws
//! keeps the shared side margin, and the blocks drawn inside the pane keep the columns it
//! reserves on their right.
//!
//! This is one half of the chrome-layout parity instrument. The other half is
//! `agnt-tty`'s `chrome_margin`, which measures the same block set on the same chrome
//! states at the same width. Both halves derive their expected geometry from
//! [`agnt_render::layout`], so the two surfaces are held to one value by construction; the
//! TTY's chrome views are crate-private, so no single test reads both.
//!
//! The block set is the chrome the user reads: the status footer, the render-stats band,
//! the composer frame, the gate card, and the boot banner. Colour is the ink oracle's, and
//! a resize's reflow past one pane height is the paint's; neither is covered here.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use unicode_width::UnicodeWidthStr;

use crate::interaction::reducer::RenderInput;
use crate::runtime::RuntimeCoordinator;
use agnt_kernel::ActiveModel;
use agnt_render::layout::{pane_columns, pane_side_margin};
use agnt_runtime::protocol::events::{
    InferenceRecord, PermissionRecord, RequestId, SessionRecord, ToolCall, Usage,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The terminal width the fixture paints at: wide enough that no block wraps, so a row's
/// blank columns are the block's own and never a wrap's.
const COLUMNS: u16 = 60;

/// The terminal height the fixture paints at: the banner, the frame, the status block and
/// the band all fit, and the transcript pane holds nothing else.
const ROWS: u16 = 20;

/// The column the status footer keeps inside the pane's own edge: the one column the TUI
/// reserves so its text lines up with the composer's text column.
const STATUS_INNER_INSET: u16 = 1;

/// The columns the status block and the band draw in: the pane less the column each keeps
/// inside its own edge.
fn content_columns() -> usize {
    usize::from(pane_columns(COLUMNS)) - 2 * usize::from(STATUS_INNER_INSET)
}

/// A coordinator at the fixture's size, holding a session's identity and one priced call.
fn coordinator() -> RuntimeCoordinator {
    let mut coord = RuntimeCoordinator::new(COLUMNS, ROWS, None);
    coord.state.status.identity.active_model = ActiveModel::new("anthropic/x");
    let usage = SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 900,
            output_tokens: 300,
            total_tokens: Some(1_200),
            reasoning_tokens: None,
            cost: Some(0.0124),
            cost_complete: true,
        },
    });
    coord.reduce_render_input(RenderInput::Record(&usage));
    coord
}

/// The rows the coordinator paints for its current state, one string per screen row.
fn painted(coord: &mut RuntimeCoordinator) -> Result<Vec<String>> {
    let mut terminal = match Terminal::new(TestBackend::new(COLUMNS, ROWS)) {
        Ok(terminal) => terminal,
        // A `TestBackend` terminal is infallible: its error type is uninhabited.
        Err(never) => match never {},
    };
    let mut live = Some(&mut terminal);
    coord.render_frame(&mut live)?;
    let buffer = terminal.backend().buffer();
    Ok((0..ROWS)
        .map(|y| {
            (0..COLUMNS)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect())
}

/// The columns `row` leaves blank on its left.
fn leading_blanks(row: &str) -> usize {
    row.chars().take_while(|ch| *ch == ' ').count()
}

/// The columns `row` leaves blank on its right, measured against the pane's width.
fn right_blanks(row: &str) -> usize {
    usize::from(COLUMNS).saturating_sub(row.trim_end().width())
}

/// The first row whose text carries `needle`.
fn row_with(rows: &[String], needle: &str) -> Result<String> {
    rows.iter()
        .find(|row| row.contains(needle))
        .cloned()
        .ok_or_else(|| format!("the pane paints the row that says {needle}: {rows:?}").into())
}

/// The rows of one framed block: from the row that opens on the frame's top rule through
/// the row that closes on its bottom rule.
fn frame_rows(rows: &[String]) -> Result<Vec<String>> {
    let top = rows
        .iter()
        .position(|row| row.contains('\u{256d}'))
        .ok_or_else(|| format!("the pane paints a frame: {rows:?}"))?;
    let bottom = rows
        .iter()
        .skip(top)
        .position(|row| row.contains('\u{2570}'))
        .map(|offset| top + offset)
        .ok_or_else(|| format!("the frame closes: {rows:?}"))?;
    Ok(rows
        .get(top..=bottom)
        .map(<[String]>::to_vec)
        .unwrap_or_default())
}

// endregion: --- Fixtures

/// The ask the gate's card answers: one edit call, with no preview band.
fn gate_ask() -> PermissionRecord {
    PermissionRecord::Requested {
        request_id: RequestId::from_minted("perm-0000000000000021"),
        call: ToolCall::new(
            "edit",
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{\"path\":\"a.txt\"}",
        ),
        rule_identity: "edit:ask".to_string(),
        scope: "call".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{\"path\":\"a.txt\"}".to_string(),
        shows_preview: false,
        preview: None,
    }
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN the session's footer paints, THEN its row SHALL open on the pane's margin and on
/// the column the status block keeps inside it, and SHALL stop inside the same edge.
#[test]
fn test_chrome_margin_tui_footer_keeps_the_pane_margin() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = coordinator();
    let margin = usize::from(pane_side_margin(COLUMNS));
    let lead = margin + usize::from(STATUS_INNER_INSET);

    // -- Exec
    let rows = painted(&mut coord)?;
    let footer = row_with(&rows, "anthropic/x")?;

    // -- Check
    assert_eq!(
        leading_blanks(&footer),
        lead,
        "the footer opens on the composer's own text column: {footer:?}"
    );
    assert!(
        footer.trim_end().width() <= lead + content_columns(),
        "the footer stops inside the pane's own right edge: {footer:?}"
    );
    Ok(())
}

/// WHEN the composer stands in its place, THEN its frame SHALL span the columns between
/// the pane's margins exactly: the shared margin blank beside each side.
#[test]
fn test_chrome_margin_tui_composer_frame_spans_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = coordinator();
    let margin = usize::from(pane_side_margin(COLUMNS));
    let pane = usize::from(pane_columns(COLUMNS));

    // -- Exec
    let rows = painted(&mut coord)?;
    let frame = frame_rows(&rows)?;

    // -- Check: every frame row stands on the pane's first column and stops one column
    // short of its last, so a frame is exactly the pane's width.
    for row in &frame {
        assert_eq!(
            leading_blanks(row),
            margin,
            "a frame row opens on the pane's margin: {row:?}"
        );
        assert_eq!(
            right_blanks(row),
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
fn test_chrome_margin_tui_gate_card_spans_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = coordinator();
    let ask = SessionRecord::Permission(gate_ask());
    coord.reduce_render_input(RenderInput::Record(&ask));
    let margin = usize::from(pane_side_margin(COLUMNS));

    // -- Exec
    let rows = painted(&mut coord)?;
    let card = frame_rows(&rows)?;

    // -- Check
    assert!(
        card.iter().any(|row| row.contains("allow once")),
        "the card carries the ask's keys: {card:?}"
    );
    for row in &card {
        assert_eq!(
            leading_blanks(row),
            margin,
            "a card row opens where the composer's frame opens: {row:?}"
        );
        assert_eq!(
            right_blanks(row),
            margin,
            "a card row stops where the composer's frame stops: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the render-stats band is on, THEN its rows SHALL be right-aligned inside the
/// status block's own columns and SHALL keep the pane's margin on the right.
#[test]
fn test_chrome_margin_tui_stats_band_stops_inside_the_margin() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = coordinator();
    coord.state.render_stats_visible = true;
    let lead = usize::from(pane_side_margin(COLUMNS)) + usize::from(STATUS_INNER_INSET);

    // -- Exec
    let rows = painted(&mut coord)?;
    let band = row_with(&rows, "tick lateness")?;

    // -- Check
    assert_eq!(
        right_blanks(&band),
        lead,
        "the band keeps the pane's margin and the block's column on its right: {band:?}"
    );
    assert!(
        leading_blanks(&band) > lead,
        "the band is right-aligned inside the status block: {band:?}"
    );
    Ok(())
}

/// WHEN the session opens, THEN the boot banner SHALL be centered inside the columns the
/// pane gives its content, and SHALL keep the pane's margin on both sides.
#[test]
fn test_chrome_margin_tui_banner_centers_inside_the_margin() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = coordinator();
    coord.state.show_startup_logo();
    let margin = usize::from(pane_side_margin(COLUMNS));
    let logo = agnt_render::transcript::entry::STARTUP_LOGOS
        .first()
        .ok_or("the pool holds a logo")?;
    let line = logo.lines().next().ok_or("the logo has rows")?.trim();

    // -- Exec
    let rows = painted(&mut coord)?;
    let banner = row_with(&rows, line)?;

    // -- Check: the row stands inside the pane's margin on both sides. Its exact centre
    // offset is the transcript pane's own rule — the TUI reserves a lane head on every row
    // it paints, the banner's included — so that offset is not the margin's to pin here.
    let span = banner.trim().width();
    let lead = leading_blanks(&banner);
    assert!(
        lead > margin,
        "the banner row stands inside the pane's margin: {banner:?}"
    );
    assert!(
        lead + span <= content_columns() + margin,
        "the banner row stops inside the content columns: {banner:?}"
    );
    Ok(())
}

// endregion: --- Drivers

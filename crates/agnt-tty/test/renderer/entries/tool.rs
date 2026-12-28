//! The tool family's goldens: the call row, the display body, the surface it
//! bands, and the count the entry owns.

use agnt_render::Theme;
use agnt_render::catalog::LaneKind;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext};

use super::{
    Result, WIDTH, bg_runs, code_display, mocha, paint, plain_display, rows, styled_rows, tool,
};

/// The entry's rows as a plan reserves them: its content plus the blank rows it
/// owns, the band's closing margin among them.
fn planned_rows(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    paint(entry, width, false, 0, use_color, theme)
}

// ---------------------------------------------------------------------------
// The call row
// ---------------------------------------------------------------------------

/// WHEN a call carries no card, THEN its rows SHALL be the call's own name under
/// the tool lane's `⚙` head and the settled glyph, and the arrowed payload under
/// it, with no arguments summary dropped.
#[test]
fn test_entries_tool_call_row_carries_the_head_and_the_call_line() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool("plugin_tool", r#"{"path":"a.rs"}"#, None);

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["  ⚙ ✓ plugin_tool", "    → {\"path\":\"a.rs\"}"]);
    Ok(())
}

/// WHEN a call carries a card, THEN its row SHALL be the compact identity alone:
/// the content under it takes the summary's place.
#[test]
fn test_entries_tool_call_row_takes_the_identity_rail() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool(
        "plugin_tool",
        r#"{"path":"a.rs"}"#,
        Some(plain_display("body")),
    );

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows.first().map(String::as_str), Some("  ⚙ ✓ plugin_tool"));
    assert_eq!(rows.get(1).map(String::as_str), Some("    body"));
    Ok(())
}

// ---------------------------------------------------------------------------
// The display body
// ---------------------------------------------------------------------------

/// WHEN a display bands, THEN every body row SHALL carry the code surface while
/// the call row above stays on the pane's base: the block the pane paints.
#[test]
fn test_entries_tool_banded_body_carries_the_code_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = mocha();
    let entry = tool(
        "nu",
        r#"{"command":"ls"}"#,
        Some(code_display("let a = 1;")),
    );
    let code = format!(
        "48;2;{};{};{}",
        theme.code_surface.r, theme.code_surface.g, theme.code_surface.b
    );
    let base = format!("48;2;{};{};{}", theme.base.r, theme.base.g, theme.base.b);

    // -- Exec
    let rows = styled_rows(&entry, WIDTH, &theme);

    // -- Check
    let call_row = rows.first().ok_or("the call row opens the entry")?;
    assert!(
        bg_runs(call_row).iter().all(|run| *run == base),
        "the call row sits on the pane's base: {call_row:?}"
    );
    let body_row = rows.get(1).ok_or("the body follows the call row")?;
    assert!(
        bg_runs(body_row).iter().all(|run| *run == code),
        "the body row sits on the code surface: {body_row:?}"
    );
    Ok(())
}

/// WHEN a display is plain, THEN no row SHALL name a surface: plain text reads as
/// prose on the pane.
#[test]
fn test_entries_tool_plain_body_names_no_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = mocha();
    let entry = tool(
        "read",
        r#"{"path":"a.rs"}"#,
        Some(plain_display("fn a() {}")),
    );
    let code = format!(
        "48;2;{};{};{}",
        theme.code_surface.r, theme.code_surface.g, theme.code_surface.b
    );

    // -- Exec
    let rows = styled_rows(&entry, WIDTH, &theme);

    // -- Check
    for row in &rows {
        assert!(
            !bg_runs(row).contains(&code),
            "a plain body paints no code surface: {row:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The band margins
// ---------------------------------------------------------------------------

/// WHEN a banded body paints, THEN it SHALL open on one empty row carrying the
/// code surface across the paint width — the band's top margin — and close on the
/// same row, byte for byte: the entry owns both ends of the band, so the pane's
/// cells and the drawer's rows agree.
#[test]
fn test_entries_tool_banded_body_opens_and_closes_on_the_band_margin() -> Result<()> {
    // -- Setup & Fixtures
    let theme = mocha();
    let entry = tool(
        "nu",
        r#"{"command":"ls"}"#,
        Some(code_display("let a = 1;")),
    );
    let surface = format!(
        "48;2;{};{};{}",
        theme.code_surface.r, theme.code_surface.g, theme.code_surface.b
    );
    let margin = format!("\u{1b}[{surface}m{}\u{1b}[0m", " ".repeat(WIDTH));

    // -- Exec
    let rows = planned_rows(&entry, WIDTH, true, &theme);
    let repainted = planned_rows(&entry, WIDTH, true, &theme);

    // -- Check: the call row, the opening margin, the body row, the closing one.
    assert_eq!(
        rows.len(),
        4,
        "call + the band's two margins + one body row: {rows:?}"
    );
    assert_eq!(repainted, rows, "the same block paints the same bytes");
    assert!(
        !bg_runs(&rows[0]).contains(&surface),
        "the call row stays on the pane's base: {:?}",
        rows[0]
    );
    assert_eq!(rows[1], margin, "the band opens on its margin row");
    assert_eq!(rows[3], margin, "the band closes on the same row");
    Ok(())
}

/// WHEN colors are off, THEN the band's margins SHALL paint bare: a piped run
/// keeps its byte shape, and the two ends stay the row with nothing to say.
#[test]
fn test_entries_tool_band_margins_are_bare_without_color() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool(
        "nu",
        r#"{"command":"ls"}"#,
        Some(code_display("let a = 1;")),
    );

    // -- Exec
    let rows = planned_rows(&entry, WIDTH, false, &Theme::default());

    // -- Check
    assert_eq!(rows.len(), 4, "call + two margins + one body row: {rows:?}");
    assert_eq!(rows[1], String::new(), "the opening margin is bare");
    assert_eq!(rows[3], String::new(), "the closing margin is bare");
    Ok(())
}

/// WHEN a display paints as prose, THEN the entry SHALL open no margin row: a
/// plain body names no surface, so nothing bands around it.
#[test]
fn test_entries_tool_plain_body_opens_no_band_margin() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool(
        "read",
        r#"{"path":"a.rs"}"#,
        Some(plain_display("fn a() {}")),
    );

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check: the body follows the call rows directly.
    assert_eq!(
        rows,
        ["  ⚙ ✓ read", "    → a.rs", "    fn a() {}"],
        "call rows + one prose row: {rows:?}"
    );
    Ok(())
}

/// WHEN a banded body is shaped, THEN the two margin rows the band opens and
/// closes with SHALL be rows of the entry: nothing else adds them.
#[test]
fn test_entries_tool_banded_rows_count_the_band_margins() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool(
        "nu",
        r#"{"command":"ls"}"#,
        Some(code_display("let a = 1;")),
    );

    // -- Exec & Check
    for width in [16usize, 24, WIDTH, 120] {
        let painted = rows(&entry, width);
        assert_eq!(
            entry.rows(&RowContext::new(width, false, 0)).len(),
            painted.len(),
            "the entry's count is the rows it paints at {width}"
        );
        assert!(
            painted.iter().filter(|row| row.is_empty()).count() == 2,
            "the band's two margins are rows of the entry at {width}: {painted:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The row stream
// ---------------------------------------------------------------------------

/// WHEN a tool entry is shaped, THEN its count SHALL be the rows its own `rows`
/// answers — at every width, including the ones that wrap.
#[test]
fn test_entries_tool_rows_are_what_it_paints() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool(
        "read",
        r#"{"path":"crates/agnt-render/src/plain.rs"}"#,
        Some(plain_display(
            "a body line long enough to wrap at the narrow widths",
        )),
    );

    // -- Exec & Check
    for width in [16usize, 24, WIDTH, 120] {
        let painted = rows(&entry, width);
        assert_eq!(
            entry.rows(&RowContext::new(width, false, 0)).len(),
            painted.len(),
            "the entry's count is the rows it paints at {width}"
        );
    }
    Ok(())
}

/// WHEN the call row wraps, THEN every row it takes SHALL reserve the status
/// indicator's columns: the lane's head is a column pair the text never enters.
#[test]
fn test_entries_tool_wrapped_call_row_keeps_the_lane_budget() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool(
        "plugin_tool",
        r#"{"path":"a path long enough to wrap past a narrow budget"}"#,
        None,
    );
    let width = 20;
    // The call row draws the status indicator, so its budget keeps those columns.
    let budget =
        agnt_render::catalog::content_wrap_width(width, true, LaneKind::Tool.prefix_width());

    // -- Exec
    let rows = rows(&entry, width);

    // -- Check: no row's body is wider than the call budget the indicator leaves.
    assert!(rows.len() > 1, "the fixture must wrap: {rows:?}");
    for row in &rows {
        let body = row
            .strip_prefix("  ⚙ ✓ ")
            .or_else(|| row.strip_prefix("    "))
            .ok_or_else(|| format!("row {row:?} carries the lane head"))?;
        assert!(
            body.chars().count() <= budget,
            "row {row:?} stays within the call budget"
        );
    }
    Ok(())
}

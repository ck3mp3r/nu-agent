use unicode_width::UnicodeWidthStr;

use crate::{rendering::theme::TuiTheme, state::AppState};

use super::format::ellipsize;
use super::test::{carries_control_byte, tail_cut};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn test_format_ellipsize_wide_glyphs_keep_cell_budget() -> Result<()> {
    // -- Setup & Fixtures
    let input = "日本語";

    // -- Exec & Check: each glyph is two cells wide, so a 3-cell budget keeps a
    // single glyph before the ellipsis.
    let three_cells = ellipsize(input, 3);
    assert_eq!(three_cells, "日…");
    assert_eq!(UnicodeWidthStr::width(three_cells.as_str()), 3);

    let two_cells = ellipsize(input, 2);
    assert_eq!(two_cells, "…");
    assert_eq!(UnicodeWidthStr::width(two_cells.as_str()), 1);
    Ok(())
}

#[test]
fn test_format_tail_ellipsize_wide_glyphs_keep_cell_budget() -> Result<()> {
    // -- Setup & Fixtures
    let input = "日本語テスト";

    // -- Exec
    let out = tail_cut(input, 6);

    // -- Check: a 6-cell budget leaves 3 cells for the suffix, one 2-cell glyph.
    assert_eq!(out, "...ト");
    assert_eq!(UnicodeWidthStr::width(out.as_str()), 5);
    Ok(())
}

/// Every status-band line is clipped through `ellipsize`, so a control byte in
/// the input must not reach the returned string.
#[test]
fn test_status_format_ellipsize_strips_control_bytes() -> Result<()> {
    // -- Setup & Fixtures: a fitting multi-line input and the same input clipped.
    let input = "error: bad\n\n  tip: try\tthis\r\nUsage: nu";

    // -- Exec
    let fitting = ellipsize(input, 200);
    let clipped = ellipsize(input, 12);

    // -- Check
    for out in [&fitting, &clipped] {
        assert!(
            !carries_control_byte(out),
            "ellipsize must return a control-free string, got: {out:?}"
        );
    }
    assert!(
        fitting.contains("error: bad") && fitting.contains("Usage: nu"),
        "a fitting line keeps its text, got: {fitting:?}"
    );
    Ok(())
}

/// `tail_ellipsize` clips the status band's right-hand segments, so it strips
/// control bytes for the same one-row contract.
#[test]
fn test_status_format_tail_ellipsize_strips_control_bytes() -> Result<()> {
    // -- Setup & Fixtures: a fitting multi-line input and the same input clipped.
    let input = "main\nbranch\tname\r\nwith a tail that must be clipped";

    // -- Exec
    let fitting = tail_cut(input, 200);
    let clipped = tail_cut(input, 12);

    // -- Check
    for out in [&fitting, &clipped] {
        assert!(
            !carries_control_byte(out),
            "tail_ellipsize must return a control-free string, got: {out:?}"
        );
    }
    assert!(
        fitting.contains("mainbranch"),
        "a fitting segment keeps its text, got: {fitting:?}"
    );
    Ok(())
}

#[test]
fn test_status_content_status_left_content_wide_glyph_identities_fit_width() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    state.status.identity.active_model = agnt_kernel::ActiveModel::new("モデル日本語テスト");
    state.set_active_agent_identity("エージェント");
    let available_width = 30;

    // -- Exec
    let line = state.status_left_content(None, &TuiTheme::default(), available_width);

    // -- Check
    let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    let width = UnicodeWidthStr::width(joined.as_str());
    assert!(
        width <= available_width,
        "status line must fit {available_width} cells, got {width}: {joined:?}"
    );
    Ok(())
}

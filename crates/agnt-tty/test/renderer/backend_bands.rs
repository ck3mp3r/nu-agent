//! TtyBackend tests: the diff band a body row carries, the code surface its
//! structure rows sit on, and the wrap that keeps the band on every row.

use agnt_render::catalog::LaneKind;
use agnt_render::{Theme, ThemeName};

use super::support::{
    DIFF_BODY, band_of, call_row_count, diff_tool_entry, gutter_escape, render_themed,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Diff band
// ---------------------------------------------------------------------------

/// A diff body row carries the theme's band as a background SGR while each of
/// its spans keeps its own foreground: the gutter's muted color rides in the same
/// escape as the band. Every other row of the banded display — the file headers,
/// the hunk header, and the context rows — carries the code surface the band sits
/// on.
#[test]
fn test_renderer_backend_diff_rows_carry_the_band_and_its_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let entry = diff_tool_entry(DIFF_BODY);
    let surface = band_of(theme.code_surface);
    let call_count = call_row_count(&entry);

    // -- Exec
    let plain = render_themed(&entry, 60, false, &theme);
    let styled = render_themed(&entry, 60, true, &theme);

    // -- Check
    let mut bars = Vec::new();
    let call_row = styled.first().ok_or("the call row opens the entry")?;
    assert!(
        call_row.contains(&band_of(theme.base)),
        "the call row sits on the pane's base: {call_row:?}"
    );
    for (plain_row, styled_row) in plain.iter().zip(&styled).skip(call_count) {
        if !plain_row.contains('│') {
            assert!(
                styled_row.contains(&surface),
                "structure row {plain_row:?} sits on the code surface: {styled_row:?}"
            );
            continue;
        }
        let band = match plain_row.chars().nth(LaneKind::Tool.prefix_width()) {
            Some('-') => band_of(theme.diff_remove_bg),
            Some('+') => band_of(theme.diff_add_bg),
            Some(' ') => {
                assert!(
                    styled_row.contains(&surface),
                    "context row keeps the code surface: {styled_row:?}"
                );
                continue;
            }
            other => return Err(format!("unexpected diff row prefix {other:?}").into()),
        };
        assert!(
            styled_row.contains(&band),
            "diff body row carries {band:?}: {styled_row:?}"
        );
        assert!(
            styled_row.contains(&gutter_escape(&theme, &band)),
            "the gutter keeps its muted foreground: {styled_row:?}"
        );
        bars.push(band);
    }
    assert_eq!(
        bars.len(),
        2,
        "the fixture carries one added and one removed row"
    );
    Ok(())
}

/// Every wrapped row of a tinted diff line carries the band, not only the row
/// the gutter sits on. The band's closing margin row is the block's last row and
/// carries the code surface, not the line's tint, so it is not one of them.
#[test]
fn test_renderer_backend_wrapped_diff_rows_all_carry_the_band() -> Result<()> {
    // -- Setup & Fixtures: the added row closes the diff, so every row after it
    // is that line's own continuation — under the band's closing margin row.
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let entry = diff_tool_entry("@@ -1 +1 @@\n+added line that runs well past the width");

    // -- Exec
    let plain = render_themed(&entry, 20, false, &theme);
    let styled = render_themed(&entry, 20, true, &theme);

    // -- Check
    let first = plain
        .iter()
        .position(|row| {
            let body = row.trim_start();
            body.starts_with('+') && !body.starts_with("+++")
        })
        .ok_or("the added row renders")?;
    let wrapped = plain.len().saturating_sub(first + 1);
    assert!(wrapped > 1, "the added row wraps: {plain:?}");
    let band = band_of(theme.diff_add_bg);
    for row in &styled[first..first + wrapped] {
        assert!(
            row.contains(&band),
            "every wrapped row carries {band:?}: {row:?}"
        );
    }
    Ok(())
}

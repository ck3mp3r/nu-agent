use unicode_width::UnicodeWidthStr;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The cue shape the overflow path builds: the keys hint plus the position
/// tail, which pushes the Status title past its title row at the popup's
/// minimum width.
const SCROLL_PANEL_OVERFLOW_CUE: &str = "↑/↓ · PgUp/PgDn · Esc · 1-6 / 128";

/// The keys-only cue every scroll panel shows while its content fits.
const SCROLL_PANEL_KEYS_CUE: &str = "↑/↓ · PgUp/PgDn · Esc";

/// At the Status popup's minimum width the position tail pushes the composed
/// title past the title row, so the title ellipsizes to that row with a
/// trailing marker instead of hard-clipping at the frame border.
#[test]
fn test_panels_scroll_panel_title_ellipsizes_overflow_cue() -> Result<()> {
    // -- Setup & Fixtures
    let unbounded = format!("Status ({SCROLL_PANEL_OVERFLOW_CUE})");
    let row_width = 40usize;

    // -- Exec
    let title = crate::runtime::panels::scroll_panel_title("Status", SCROLL_PANEL_OVERFLOW_CUE, 42);

    // -- Check
    assert!(
        UnicodeWidthStr::width(unbounded.as_str()) > row_width,
        "the fixture must overflow the {row_width}-cell title row; unbounded: {unbounded:?}"
    );
    assert_eq!(
        UnicodeWidthStr::width(title.as_str()),
        row_width,
        "the title must fill the {row_width}-cell title row; title: {title:?}"
    );
    assert!(
        title.ends_with('…'),
        "the overflowing title must ellipsize with a marker; title: {title:?}"
    );
    Ok(())
}

/// The keys-only Status title fits the title row at the popup's minimum width,
/// so it renders verbatim with no marker.
#[test]
fn test_panels_scroll_panel_title_renders_fitting_cue_verbatim() -> Result<()> {
    // -- Setup & Fixtures
    let expected = format!("Status ({SCROLL_PANEL_KEYS_CUE})");
    let row_width = 40usize;

    // -- Exec
    let title = crate::runtime::panels::scroll_panel_title("Status", SCROLL_PANEL_KEYS_CUE, 42);

    // -- Check
    assert!(
        UnicodeWidthStr::width(expected.as_str()) <= row_width,
        "the fixture must fit the {row_width}-cell title row; expected: {expected:?}"
    );
    assert_eq!(
        title, expected,
        "a fitting title must render verbatim with no marker"
    );
    Ok(())
}

/// The title never exceeds the title row across the Status popup's whole width
/// range: it truncates to the row while it overflows and renders whole once the
/// overflow cue fits.
#[test]
fn test_panels_scroll_panel_title_fits_title_row_at_every_popup_width() -> Result<()> {
    // -- Setup & Fixtures: the unbounded title the renderer would clip.
    let unbounded = format!("Status ({SCROLL_PANEL_OVERFLOW_CUE})");
    let unbounded_width = UnicodeWidthStr::width(unbounded.as_str());

    // -- Exec & Check: popup widths 42..=72 span the Status popup's range.
    for popup_width in 42u16..=72 {
        let title = crate::runtime::panels::scroll_panel_title(
            "Status",
            SCROLL_PANEL_OVERFLOW_CUE,
            popup_width,
        );
        let row_width = usize::from(popup_width.saturating_sub(2));
        assert_eq!(
            UnicodeWidthStr::width(title.as_str()),
            unbounded_width.min(row_width),
            "the title must fill the {row_width}-cell title row at popup width \
             {popup_width}; title: {title:?}"
        );
        if unbounded_width > row_width {
            assert!(
                title.ends_with('…'),
                "the overflowing title must truncate at popup width {popup_width}; \
                 title: {title:?}"
            );
        } else {
            assert_eq!(
                title, unbounded,
                "the fitting title must render verbatim at popup width {popup_width}"
            );
        }
    }
    Ok(())
}

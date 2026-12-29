use unicode_width::UnicodeWidthStr;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The scroll panels' border title is the base panel label alone: the position
/// cue rides a row inside the popup, so it neither enters nor clips the title.
#[test]
fn test_panels_scroll_panel_title_is_the_base_label_only() -> Result<()> {
    // -- Exec & Check
    for base in ["Help", "Status", "Skills"] {
        for popup_width in 42u16..=120 {
            assert_eq!(
                crate::runtime::panels::scroll_panel_title(base, popup_width),
                base,
                "the {base} panel title at popup width {popup_width} is the bare label"
            );
        }
    }
    Ok(())
}

/// The base label still ellipsizes at the title row — the popup width less the
/// two border corners — so a long label never hard-clips at the frame.
#[test]
fn test_panels_scroll_panel_title_ellipsizes_at_the_title_row() -> Result<()> {
    // -- Setup & Fixtures
    let base = "Status ".repeat(12);
    let popup_width = 42u16;
    let row_width = usize::from(popup_width - 2);

    // -- Exec
    let title = crate::runtime::panels::scroll_panel_title(&base, popup_width);

    // -- Check
    assert!(
        UnicodeWidthStr::width(base.as_str()) > row_width,
        "the fixture label must overflow the {row_width}-cell title row"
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

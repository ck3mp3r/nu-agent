//! `TtyView` tests: the theme family, the background a row's surface selects,
//! the tint that overrides it, and the head that inherits it.

use agnt_render::catalog::{LaneKind, LaneLine};
use agnt_render::transcript::ir::{DiffTint, RowSurface, StyleHint};

use super::TtyView;
use super::ansi_support::{
    LATTE_BASE, MOCHA_BASE, all_hints, background_of, latte, mocha, on_surface, sgr_sequences,
    slots_theme, style_text,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Theme family and attributes
// ---------------------------------------------------------------------------

/// WHEN the theme is Catppuccin Latte, THE `style_text` function SHALL paint
/// Latte's own slots: the same hint, a different family.
#[test]
fn test_ansi_style_text_latte_paints_its_own_slots() {
    // Catppuccin Latte green and red.
    assert_eq!(
        style_text("ok", &StyleHint::Success, &latte(), true),
        format!("\x1b[38;2;64;160;43;{LATTE_BASE}mok\x1b[0m")
    );
    assert_eq!(
        style_text("bad", &StyleHint::Error, &latte(), true),
        format!("\x1b[38;2;210;15;57;{LATTE_BASE}mbad\x1b[0m")
    );
}

/// WHEN any hint is styled, THE `style_text` function SHALL select exactly one
/// background: the theme's base, because the caller named no surface.
#[test]
fn test_ansi_style_text_styled_output_carries_the_base_background() -> Result<()> {
    for hint in all_hints() {
        for (theme, base) in [(mocha(), MOCHA_BASE), (latte(), LATTE_BASE)] {
            let styled = style_text("x", &hint, &theme, true);
            let backgrounds: Vec<String> = sgr_sequences(&styled)
                .into_iter()
                .filter_map(|params| background_of(&params))
                .collect();
            assert_eq!(
                backgrounds.len(),
                1,
                "{hint:?} must select one background: {styled:?}"
            );
            assert_eq!(
                backgrounds[0], base,
                "{hint:?} must paint the pane's base: {styled:?}"
            );
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Row surfaces
// ---------------------------------------------------------------------------

/// WHEN a row names a surface, THEN that surface's theme slot SHALL paint every
/// cell of it: the lane's head, the text, and the cells past the text.
#[test]
fn test_ansi_row_surface_paints_its_theme_slot() -> Result<()> {
    // -- Setup & Fixtures: distinct slots, so the assertion names which one ran.
    let theme = slots_theme();
    let head = LaneLine::new(LaneKind::Assistant).head(None, false);

    // -- Exec & Check
    let cases = [
        (RowSurface::User, "48;2;10;10;10"),
        (RowSurface::Code, "48;2;20;20;20"),
    ];
    for (surface, expected) in cases {
        let line = on_surface("row", StyleHint::Normal, surface);
        let row = line.styled_row(&head, 10, true, &theme, theme.text);
        let backgrounds: Vec<String> = sgr_sequences(&row)
            .into_iter()
            .filter_map(|params| background_of(&params))
            .collect();
        assert!(
            backgrounds.len() > 1,
            "{surface:?} paints several runs: {row:?}"
        );
        for background in backgrounds {
            assert_eq!(background, expected, "{surface:?}: {row:?}");
        }
    }
    Ok(())
}

/// WHEN a row carries a tint, THEN the tint SHALL win over the surface the row
/// sits on, over every cell of the row; a context row keeps that surface.
#[test]
fn test_ansi_diff_tint_wins_over_the_row_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let head = LaneLine::new(LaneKind::Tool).head(None, false);

    // -- Exec & Check
    let cases = [
        ("48;2;30;30;30", DiffTint::Add),
        ("48;2;31;31;31", DiffTint::Remove),
        ("48;2;20;20;20", DiffTint::Context),
    ];
    for (expected, tint) in cases {
        let mut line = on_surface("row", StyleHint::DiffAdd, RowSurface::Code);
        line.diff_tint = Some(tint.clone());
        let row = line.styled_row(&head, 12, true, &theme, theme.text);
        assert!(
            row.contains(expected),
            "{tint:?} must carry {expected}: {row:?}"
        );
        let backgrounds: Vec<String> = sgr_sequences(&row)
            .into_iter()
            .filter_map(|params| background_of(&params))
            .collect();
        assert!(
            backgrounds.iter().all(|background| *background == expected),
            "{tint:?} paints every cell of the row: {row:?}"
        );
    }
    Ok(())
}

/// WHEN a row paints a head, THEN the head SHALL carry the row's background:
/// the gutter cells are cells of the row.
#[test]
fn test_ansi_styled_head_carries_the_row_background() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let line = on_surface("body", StyleHint::Normal, RowSurface::User);
    let head = LaneLine::new(LaneKind::User).head(None, false);

    // -- Exec
    let painted = line.styled_head(&head, true, &theme);

    // -- Check
    assert_eq!(
        painted,
        format!("\x1b[2;38;2;11;11;11;48;2;10;10;10m{}\x1b[0m", head.text()),
        "the head paints the lane's marker accent, dimmed, over the row's surface"
    );
    Ok(())
}

/// WHEN a lane's marker is painted, THEN the gutter SHALL carry the lane's accent
/// and the rail's one dim together: the dim is the marker's own, so it belongs in
/// the marker's escape rather than in the ink of any text role.
#[test]
fn test_ansi_lane_marker_carries_the_lane_accent_and_the_dim() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let cases = [
        (LaneKind::User, theme.user_accent),
        (LaneKind::Tool, theme.accent),
        (LaneKind::Compaction, theme.muted),
        (LaneKind::Assistant, theme.muted),
        (LaneKind::Reasoning, theme.muted),
        (LaneKind::System, theme.notice),
        (LaneKind::Banner, theme.banner),
    ];

    // -- Exec & Check
    for (lane, accent) in cases {
        let head = LaneLine::new(lane).head(None, false);
        let painted = style_text(head.marker, &head.marker_hint, &theme, true);
        assert_eq!(
            painted,
            format!(
                "\x1b[2;38;2;{};{};{};48;2;1;1;1m{}\x1b[0m",
                accent.r, accent.g, accent.b, head.marker
            ),
            "{lane:?} paints its marker dim in the lane accent"
        );
    }
    Ok(())
}

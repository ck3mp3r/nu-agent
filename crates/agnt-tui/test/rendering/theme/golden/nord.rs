//! The Nord golden palette: `ThemeName::Nord` resolves to the RGB values the
//! Nord specification names.
//!
//! The expectation is the test's own fixture, never the crate that supplies the
//! values, so the pin cannot drift with the implementation.

use agnt_render::ThemeName;

use super::theme_support_test::{NordPalette, canonical};

/// WHEN `ThemeName::Nord` resolves, THE canonical palette SHALL carry the
/// official Nord values, slot for slot.
#[test]
fn nord_resolves_to_the_official_values() {
    let expected = NordPalette::nord();
    let palette = ThemeName::Nord.resolve();

    assert_eq!(palette.bg, canonical(expected.nord0), "Nord bg");
    assert_eq!(palette.fg, canonical(expected.nord6), "Nord fg");
    assert_eq!(palette.muted, canonical(expected.nord3), "Nord muted");
    assert_eq!(palette.faint, canonical(expected.nord2), "Nord faint");
    assert_eq!(palette.subtle, canonical(expected.nord4), "Nord subtle");
    assert_eq!(palette.surface, canonical(expected.nord1), "Nord surface");
    assert_eq!(
        palette.surface_alt,
        canonical(expected.nord2),
        "Nord surface_alt"
    );
    assert_eq!(palette.accent, canonical(expected.nord8), "Nord accent");
    assert_eq!(palette.info, canonical(expected.nord9), "Nord info");
    assert_eq!(palette.success, canonical(expected.nord14), "Nord success");
    assert_eq!(palette.warning, canonical(expected.nord13), "Nord warning");
    assert_eq!(palette.error, canonical(expected.nord11), "Nord error");
    assert_eq!(palette.user, canonical(expected.nord15), "Nord user");
    assert_eq!(
        palette.assistant,
        canonical(expected.nord15),
        "Nord assistant"
    );
    assert_eq!(palette.tool, canonical(expected.nord10), "Nord tool");

    let heading = [
        expected.nord9,
        expected.nord11,
        expected.nord12,
        expected.nord13,
        expected.nord14,
        expected.nord8,
        expected.nord15,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "Nord heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.nord15));
    assert_eq!(markdown.link_url, canonical(expected.nord9));
    assert_eq!(markdown.quote, canonical(expected.nord15));
    assert_eq!(markdown.list_marker, canonical(expected.nord7));
    assert_eq!(markdown.emphasis, canonical(expected.nord11));
    assert_eq!(markdown.inline_code, canonical(expected.nord14));
    assert_eq!(markdown.code_keyword, canonical(expected.nord15));
    assert_eq!(markdown.code_type, canonical(expected.nord13));
    assert_eq!(markdown.code_function, canonical(expected.nord9));
    assert_eq!(markdown.code_variable, canonical(expected.nord6));
    assert_eq!(markdown.code_constant, canonical(expected.nord12));
    assert_eq!(markdown.code_string, canonical(expected.nord14));
    assert_eq!(markdown.code_number, canonical(expected.nord12));
    assert_eq!(markdown.code_operator, canonical(expected.nord8));
    assert_eq!(markdown.code_punctuation, canonical(expected.nord3));
    assert_eq!(markdown.code_comment, canonical(expected.nord3));

    assert_eq!(palette.diff_context, None, "Nord context surface");
}

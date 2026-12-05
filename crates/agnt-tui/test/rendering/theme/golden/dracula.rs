//! The Dracula golden palette: `ThemeName::Dracula` resolves to the RGB values
//! the Dracula palette names.
//!
//! The expectation is the test's own fixture, never the crate that supplies the
//! values, so the pin cannot drift with the implementation. Dracula is one dark
//! palette, so one test covers it. The diff tints are derived from the success
//! and error tones, so the golden pins the tones and not the derived shades.

use agnt_render::ThemeName;

use super::theme_support_test::{DraculaPalette, canonical};

/// WHEN `ThemeName::Dracula` resolves, THE canonical palette SHALL carry the
/// Dracula values, slot for slot.
#[test]
fn dracula_resolves_to_the_official_values() {
    let expected = DraculaPalette::dracula();
    let palette = ThemeName::Dracula.resolve();

    assert_eq!(palette.bg, canonical(expected.bg), "Dracula bg");
    assert_eq!(palette.fg, canonical(expected.fg), "Dracula fg");
    assert_eq!(palette.muted, canonical(expected.comment), "Dracula muted");
    assert_eq!(
        palette.faint,
        canonical(expected.selection),
        "Dracula faint"
    );
    assert_eq!(palette.subtle, canonical(expected.fg), "Dracula subtle");
    assert_eq!(
        palette.surface,
        canonical(expected.selection),
        "Dracula surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.selection),
        "Dracula surface_alt"
    );
    assert_eq!(palette.accent, canonical(expected.purple), "Dracula accent");
    assert_eq!(palette.info, canonical(expected.cyan), "Dracula info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "Dracula success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "Dracula warning"
    );
    assert_eq!(palette.error, canonical(expected.red), "Dracula error");
    assert_eq!(palette.user, canonical(expected.pink), "Dracula user");
    assert_eq!(
        palette.assistant,
        canonical(expected.pink),
        "Dracula assistant"
    );
    assert_eq!(palette.tool, canonical(expected.purple), "Dracula tool");

    let heading = [
        expected.cyan,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.purple,
        expected.pink,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "Dracula heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.pink));
    assert_eq!(markdown.link_url, canonical(expected.cyan));
    assert_eq!(markdown.quote, canonical(expected.pink));
    assert_eq!(markdown.list_marker, canonical(expected.cyan));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.purple));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.cyan));
    assert_eq!(markdown.code_variable, canonical(expected.fg));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.comment));
    assert_eq!(markdown.code_comment, canonical(expected.comment));

    assert_eq!(palette.diff_context, None, "Dracula context surface");
}

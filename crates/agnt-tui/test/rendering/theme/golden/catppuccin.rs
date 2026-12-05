//! The Catppuccin golden palette: every Catppuccin theme name resolves to the
//! RGB values its flavor specifies.
//!
//! The expectation is the test's own fixture, never the crate that now supplies
//! the values, so the pin cannot drift with the implementation.

use agnt_render::ThemeName;

use super::theme_support_test::{CatppuccinPalette, canonical};

/// WHEN each Catppuccin `ThemeName` resolves, THE canonical palette SHALL carry
/// the pre-refactor RGB values of its Catppuccin flavor, slot for slot.
#[test]
fn resolved_palettes_match_the_official_flavor_values() {
    let cases = [
        (ThemeName::CatppuccinMocha, CatppuccinPalette::mocha()),
        (ThemeName::CatppuccinLatte, CatppuccinPalette::latte()),
        (ThemeName::CatppuccinFrappe, CatppuccinPalette::frappe()),
        (
            ThemeName::CatppuccinMacchiato,
            CatppuccinPalette::macchiato(),
        ),
    ];

    for (name, expected) in cases {
        let palette = name.resolve();

        assert_eq!(palette.bg, canonical(expected.base), "{name:?} bg");
        assert_eq!(palette.fg, canonical(expected.text), "{name:?} fg");
        assert_eq!(
            palette.muted,
            canonical(expected.overlay1),
            "{name:?} muted"
        );
        assert_eq!(
            palette.faint,
            canonical(expected.overlay0),
            "{name:?} faint"
        );
        assert_eq!(
            palette.subtle,
            canonical(expected.subtext0),
            "{name:?} subtle"
        );
        assert_eq!(
            palette.surface,
            canonical(expected.surface0),
            "{name:?} surface"
        );
        assert_eq!(
            palette.surface_alt,
            canonical(expected.surface1),
            "{name:?} surface_alt"
        );
        assert_eq!(
            palette.accent,
            canonical(expected.sapphire),
            "{name:?} accent"
        );
        assert_eq!(palette.info, canonical(expected.blue), "{name:?} info");
        assert_eq!(
            palette.success,
            canonical(expected.green),
            "{name:?} success"
        );
        assert_eq!(
            palette.warning,
            canonical(expected.yellow),
            "{name:?} warning"
        );
        assert_eq!(palette.error, canonical(expected.red), "{name:?} error");
        assert_eq!(palette.user, canonical(expected.lavender), "{name:?} user");
        assert_eq!(
            palette.assistant,
            canonical(expected.lavender),
            "{name:?} assistant"
        );
        assert_eq!(palette.tool, canonical(expected.mauve), "{name:?} tool");

        let heading = [
            expected.blue,
            expected.red,
            expected.peach,
            expected.yellow,
            expected.green,
            expected.sapphire,
            expected.lavender,
        ];
        for (level, color) in heading.into_iter().enumerate() {
            assert_eq!(
                palette.markdown.heading[level],
                canonical(color),
                "{name:?} heading[{level}]"
            );
        }

        let markdown = palette.markdown;
        assert_eq!(markdown.link, canonical(expected.lavender));
        assert_eq!(markdown.link_url, canonical(expected.blue));
        assert_eq!(markdown.quote, canonical(expected.pink));
        assert_eq!(markdown.list_marker, canonical(expected.teal));
        assert_eq!(markdown.emphasis, canonical(expected.red));
        assert_eq!(markdown.inline_code, canonical(expected.green));
        assert_eq!(markdown.code_keyword, canonical(expected.mauve));
        assert_eq!(markdown.code_type, canonical(expected.yellow));
        assert_eq!(markdown.code_function, canonical(expected.blue));
        assert_eq!(markdown.code_variable, canonical(expected.text));
        assert_eq!(markdown.code_constant, canonical(expected.peach));
        assert_eq!(markdown.code_string, canonical(expected.green));
        assert_eq!(markdown.code_number, canonical(expected.peach));
        assert_eq!(markdown.code_operator, canonical(expected.sky));
        assert_eq!(markdown.code_punctuation, canonical(expected.overlay2));
        assert_eq!(markdown.code_comment, canonical(expected.overlay2));

        assert_eq!(palette.diff_context, None, "{name:?} context surface");
    }
}

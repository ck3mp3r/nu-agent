//! The Solarized golden palettes: both Solarized theme names resolve to the RGB
//! values the Solarized specification names.
//!
//! The expectation is the test's own fixture, never the crate that supplies the
//! values, so the pin cannot drift with the implementation. The two modes share
//! every hue and differ only in the gray ladder, so the two tests differ in the
//! gray slots alone.

use agnt_render::ThemeName;

use super::theme_support_test::{SolarizedPalette, canonical};

/// WHEN `ThemeName::SolarizedDark` resolves, THE canonical palette SHALL carry
/// the official Solarized dark values, slot for slot.
#[test]
fn solarized_dark_resolves_to_the_official_values() {
    let expected = SolarizedPalette::solarized_dark();
    let palette = ThemeName::SolarizedDark.resolve();

    assert_eq!(palette.bg, canonical(expected.base03), "SolarizedDark bg");
    assert_eq!(palette.fg, canonical(expected.base0), "SolarizedDark fg");
    assert_eq!(
        palette.muted,
        canonical(expected.base01),
        "SolarizedDark muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.base02),
        "SolarizedDark faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.base00),
        "SolarizedDark subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.base02),
        "SolarizedDark surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.base02),
        "SolarizedDark surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.cyan),
        "SolarizedDark accent"
    );
    assert_eq!(palette.info, canonical(expected.blue), "SolarizedDark info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "SolarizedDark success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "SolarizedDark warning"
    );
    assert_eq!(
        palette.error,
        canonical(expected.red),
        "SolarizedDark error"
    );
    assert_eq!(
        palette.user,
        canonical(expected.violet),
        "SolarizedDark user"
    );
    assert_eq!(
        palette.assistant,
        canonical(expected.violet),
        "SolarizedDark assistant"
    );
    assert_eq!(
        palette.tool,
        canonical(expected.magenta),
        "SolarizedDark tool"
    );

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.cyan,
        expected.violet,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "SolarizedDark heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.violet));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.magenta));
    assert_eq!(markdown.list_marker, canonical(expected.cyan));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.magenta));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.base0));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.base01));
    assert_eq!(markdown.code_comment, canonical(expected.base01));

    assert_eq!(palette.diff_context, None, "SolarizedDark context surface");
}

/// WHEN `ThemeName::SolarizedLight` resolves, THE canonical palette SHALL carry
/// the official Solarized light values, slot for slot.
#[test]
fn solarized_light_resolves_to_the_official_values() {
    let expected = SolarizedPalette::solarized_light();
    let palette = ThemeName::SolarizedLight.resolve();

    assert_eq!(palette.bg, canonical(expected.base3), "SolarizedLight bg");
    assert_eq!(palette.fg, canonical(expected.base00), "SolarizedLight fg");
    assert_eq!(
        palette.muted,
        canonical(expected.base0),
        "SolarizedLight muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.base1),
        "SolarizedLight faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.base00),
        "SolarizedLight subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.base2),
        "SolarizedLight surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.base2),
        "SolarizedLight surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.cyan),
        "SolarizedLight accent"
    );
    assert_eq!(
        palette.info,
        canonical(expected.blue),
        "SolarizedLight info"
    );
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "SolarizedLight success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "SolarizedLight warning"
    );
    assert_eq!(
        palette.error,
        canonical(expected.red),
        "SolarizedLight error"
    );
    assert_eq!(
        palette.user,
        canonical(expected.violet),
        "SolarizedLight user"
    );
    assert_eq!(
        palette.assistant,
        canonical(expected.violet),
        "SolarizedLight assistant"
    );
    assert_eq!(
        palette.tool,
        canonical(expected.magenta),
        "SolarizedLight tool"
    );

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.cyan,
        expected.violet,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "SolarizedLight heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.violet));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.magenta));
    assert_eq!(markdown.list_marker, canonical(expected.cyan));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.magenta));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.base00));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.base0));
    assert_eq!(markdown.code_comment, canonical(expected.base0));

    assert_eq!(palette.diff_context, None, "SolarizedLight context surface");
}

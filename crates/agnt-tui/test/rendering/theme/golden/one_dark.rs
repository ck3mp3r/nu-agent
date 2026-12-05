//! The One golden palettes: `ThemeName::OneDark` and `ThemeName::OneLight`
//! resolve to the RGB values each One column names.
//!
//! The expectation is the test's own fixture, never the crate that supplies the
//! values, so the pin cannot drift with the implementation. The diff tints are
//! derived from the success and error tones, so the goldens pin the tones and not
//! the derived shades.

use agnt_render::ThemeName;

use super::theme_support_test::{OneDarkPalette, OneLightPalette, canonical};

/// WHEN `ThemeName::OneDark` resolves, THE canonical palette SHALL carry the One
/// Dark values, slot for slot.
#[test]
fn one_dark_resolves_to_the_published_values() {
    let expected = OneDarkPalette::one_dark();
    let palette = ThemeName::OneDark.resolve();

    assert_eq!(palette.bg, canonical(expected.bg), "One Dark bg");
    assert_eq!(palette.fg, canonical(expected.fg), "One Dark fg");
    assert_eq!(palette.muted, canonical(expected.comment), "One Dark muted");
    assert_eq!(
        palette.faint,
        canonical(expected.selection),
        "One Dark faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.comment),
        "One Dark subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.selection),
        "One Dark surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.selection),
        "One Dark surface_alt"
    );
    assert_eq!(palette.accent, canonical(expected.blue), "One Dark accent");
    assert_eq!(palette.info, canonical(expected.blue), "One Dark info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "One Dark success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "One Dark warning"
    );
    assert_eq!(palette.error, canonical(expected.red), "One Dark error");
    assert_eq!(palette.user, canonical(expected.violet), "One Dark user");
    assert_eq!(
        palette.assistant,
        canonical(expected.violet),
        "One Dark assistant"
    );
    assert_eq!(palette.tool, canonical(expected.violet), "One Dark tool");

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.violet,
        expected.violet,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "One Dark heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.violet));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.violet));
    assert_eq!(markdown.list_marker, canonical(expected.cyan));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.violet));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.fg));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.comment));
    assert_eq!(markdown.code_comment, canonical(expected.comment));

    assert_eq!(palette.diff_context, None, "One Dark context surface");
}

/// WHEN `ThemeName::OneLight` resolves, THE canonical palette SHALL carry the One
/// Light values, slot for slot: one gray fills the three quiet steps, and the
/// surfaces take the set's selection shade.
#[test]
fn one_light_resolves_to_the_published_values() {
    let expected = OneLightPalette::one_light();
    let palette = ThemeName::OneLight.resolve();

    assert_eq!(palette.bg, canonical(expected.bg), "One Light bg");
    assert_eq!(palette.fg, canonical(expected.fg), "One Light fg");
    assert_eq!(palette.muted, canonical(expected.gray), "One Light muted");
    assert_eq!(palette.faint, canonical(expected.gray), "One Light faint");
    assert_eq!(palette.subtle, canonical(expected.gray), "One Light subtle");
    assert_eq!(
        palette.surface,
        canonical(expected.selection),
        "One Light surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.selection),
        "One Light surface_alt"
    );
    assert_eq!(palette.accent, canonical(expected.blue), "One Light accent");
    assert_eq!(palette.info, canonical(expected.blue), "One Light info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "One Light success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "One Light warning"
    );
    assert_eq!(palette.error, canonical(expected.red), "One Light error");
    assert_eq!(palette.user, canonical(expected.violet), "One Light user");
    assert_eq!(
        palette.assistant,
        canonical(expected.violet),
        "One Light assistant"
    );
    assert_eq!(palette.tool, canonical(expected.violet), "One Light tool");

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.violet,
        expected.violet,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "One Light heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.violet));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.violet));
    assert_eq!(markdown.list_marker, canonical(expected.cyan));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.violet));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.fg));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.gray));
    assert_eq!(markdown.code_comment, canonical(expected.gray));

    assert_eq!(palette.diff_context, None, "One Light context surface");
}

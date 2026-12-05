//! The Gruvbox golden palettes: both Gruvbox theme names resolve to the RGB
//! values the gruvbox specification names.
//!
//! The expectation is the test's own fixture, never the crate that supplies the
//! values, so the pin cannot drift with the implementation.

use agnt_render::ThemeName;

use super::theme_support_test::{GruvboxPalette, canonical};

/// WHEN `ThemeName::GruvboxDark` resolves, THE canonical palette SHALL carry
/// the official Gruvbox dark values, slot for slot.
#[test]
fn gruvbox_dark_resolves_to_the_official_values() {
    let expected = GruvboxPalette::gruvbox_dark();
    let palette = ThemeName::GruvboxDark.resolve();

    assert_eq!(palette.bg, canonical(expected.dark0), "GruvboxDark bg");
    assert_eq!(palette.fg, canonical(expected.light1), "GruvboxDark fg");
    assert_eq!(
        palette.muted,
        canonical(expected.dark4),
        "GruvboxDark muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.dark3),
        "GruvboxDark faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.light4),
        "GruvboxDark subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.dark1),
        "GruvboxDark surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.dark2),
        "GruvboxDark surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.aqua),
        "GruvboxDark accent"
    );
    assert_eq!(palette.info, canonical(expected.blue), "GruvboxDark info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "GruvboxDark success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "GruvboxDark warning"
    );
    assert_eq!(palette.error, canonical(expected.red), "GruvboxDark error");
    assert_eq!(palette.user, canonical(expected.purple), "GruvboxDark user");
    assert_eq!(
        palette.assistant,
        canonical(expected.purple),
        "GruvboxDark assistant"
    );
    assert_eq!(palette.tool, canonical(expected.violet), "GruvboxDark tool");

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.aqua,
        expected.purple,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "GruvboxDark heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.purple));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.purple));
    assert_eq!(markdown.list_marker, canonical(expected.aqua));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.violet));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.light1));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.aqua));
    assert_eq!(markdown.code_punctuation, canonical(expected.gray));
    assert_eq!(markdown.code_comment, canonical(expected.gray));

    assert_eq!(palette.diff_context, None, "GruvboxDark context surface");
}

/// WHEN `ThemeName::GruvboxLight` resolves, THE canonical palette SHALL carry
/// the official Gruvbox light values, slot for slot.
#[test]
fn gruvbox_light_resolves_to_the_official_values() {
    let expected = GruvboxPalette::gruvbox_light();
    let palette = ThemeName::GruvboxLight.resolve();

    assert_eq!(palette.bg, canonical(expected.light0), "GruvboxLight bg");
    assert_eq!(palette.fg, canonical(expected.dark1), "GruvboxLight fg");
    assert_eq!(
        palette.muted,
        canonical(expected.dark3),
        "GruvboxLight muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.gray),
        "GruvboxLight faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.dark2),
        "GruvboxLight subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.light1),
        "GruvboxLight surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.light2),
        "GruvboxLight surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.aqua),
        "GruvboxLight accent"
    );
    assert_eq!(palette.info, canonical(expected.blue), "GruvboxLight info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "GruvboxLight success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "GruvboxLight warning"
    );
    assert_eq!(palette.error, canonical(expected.red), "GruvboxLight error");
    assert_eq!(
        palette.user,
        canonical(expected.purple),
        "GruvboxLight user"
    );
    assert_eq!(
        palette.assistant,
        canonical(expected.purple),
        "GruvboxLight assistant"
    );
    assert_eq!(
        palette.tool,
        canonical(expected.violet),
        "GruvboxLight tool"
    );

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.aqua,
        expected.purple,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "GruvboxLight heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.purple));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.purple));
    assert_eq!(markdown.list_marker, canonical(expected.aqua));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.violet));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.dark1));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.aqua));
    assert_eq!(markdown.code_punctuation, canonical(expected.gray));
    assert_eq!(markdown.code_comment, canonical(expected.gray));

    assert_eq!(palette.diff_context, None, "GruvboxLight context surface");
}

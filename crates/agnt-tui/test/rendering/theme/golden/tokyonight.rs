//! The Tokyo Night golden palettes: all three Tokyo Night theme names resolve to
//! the RGB values the Tokyo Night palette names.
//!
//! The expectation is the test's own fixture, never the crate that supplies the
//! values, so the pin cannot drift with the implementation. Night and Storm
//! share every hue and differ only in the pane base, so their two tests differ in
//! the `bg` slot alone; Day is the light column.

use agnt_render::ThemeName;

use super::theme_support_test::{TokyoNightPalette, canonical};

/// WHEN `ThemeName::TokyoNight` resolves, THE canonical palette SHALL carry the
/// Tokyo Night values, slot for slot.
#[test]
fn tokyo_night_resolves_to_the_official_values() {
    let expected = TokyoNightPalette::tokyo_night();
    let palette = ThemeName::TokyoNight.resolve();

    assert_eq!(palette.bg, canonical(expected.bg), "TokyoNight bg");
    assert_eq!(palette.fg, canonical(expected.fg), "TokyoNight fg");
    assert_eq!(
        palette.muted,
        canonical(expected.comment),
        "TokyoNight muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.bg_highlight),
        "TokyoNight faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.fg_dark),
        "TokyoNight subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.bg_highlight),
        "TokyoNight surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.bg_highlight),
        "TokyoNight surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.teal),
        "TokyoNight accent"
    );
    assert_eq!(palette.info, canonical(expected.blue), "TokyoNight info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "TokyoNight success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "TokyoNight warning"
    );
    assert_eq!(palette.error, canonical(expected.red), "TokyoNight error");
    assert_eq!(palette.user, canonical(expected.magenta), "TokyoNight user");
    assert_eq!(
        palette.assistant,
        canonical(expected.magenta),
        "TokyoNight assistant"
    );
    assert_eq!(palette.tool, canonical(expected.purple), "TokyoNight tool");

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.teal,
        expected.magenta,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "TokyoNight heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.magenta));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.magenta));
    assert_eq!(markdown.list_marker, canonical(expected.teal));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.purple));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.fg));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.comment));
    assert_eq!(markdown.code_comment, canonical(expected.comment));

    assert_eq!(palette.diff_context, None, "TokyoNight context surface");
}

/// WHEN `ThemeName::TokyoNightStorm` resolves, THE canonical palette SHALL carry
/// the Tokyo Night Storm values, slot for slot: the Night column over the
/// Storm base.
#[test]
fn tokyo_night_storm_resolves_to_the_official_values() {
    let expected = TokyoNightPalette::tokyo_night_storm();
    let palette = ThemeName::TokyoNightStorm.resolve();

    assert_eq!(palette.bg, canonical(expected.bg), "TokyoNightStorm bg");
    assert_eq!(palette.fg, canonical(expected.fg), "TokyoNightStorm fg");
    assert_eq!(
        palette.muted,
        canonical(expected.comment),
        "TokyoNightStorm muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.bg_highlight),
        "TokyoNightStorm faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.fg_dark),
        "TokyoNightStorm subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.bg_highlight),
        "TokyoNightStorm surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.bg_highlight),
        "TokyoNightStorm surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.teal),
        "TokyoNightStorm accent"
    );
    assert_eq!(
        palette.info,
        canonical(expected.blue),
        "TokyoNightStorm info"
    );
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "TokyoNightStorm success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "TokyoNightStorm warning"
    );
    assert_eq!(
        palette.error,
        canonical(expected.red),
        "TokyoNightStorm error"
    );
    assert_eq!(
        palette.user,
        canonical(expected.magenta),
        "TokyoNightStorm user"
    );
    assert_eq!(
        palette.assistant,
        canonical(expected.magenta),
        "TokyoNightStorm assistant"
    );
    assert_eq!(
        palette.tool,
        canonical(expected.purple),
        "TokyoNightStorm tool"
    );

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.teal,
        expected.magenta,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "TokyoNightStorm heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.magenta));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.magenta));
    assert_eq!(markdown.list_marker, canonical(expected.teal));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.purple));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.fg));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.comment));
    assert_eq!(markdown.code_comment, canonical(expected.comment));

    assert_eq!(
        palette.diff_context, None,
        "TokyoNightStorm context surface"
    );
}

/// WHEN `ThemeName::TokyoNightDay` resolves, THE canonical palette SHALL carry
/// the Tokyo Night Day values, slot for slot.
#[test]
fn tokyo_night_day_resolves_to_the_official_values() {
    let expected = TokyoNightPalette::tokyo_night_day();
    let palette = ThemeName::TokyoNightDay.resolve();

    assert_eq!(palette.bg, canonical(expected.bg), "TokyoNightDay bg");
    assert_eq!(palette.fg, canonical(expected.fg), "TokyoNightDay fg");
    assert_eq!(
        palette.muted,
        canonical(expected.comment),
        "TokyoNightDay muted"
    );
    assert_eq!(
        palette.faint,
        canonical(expected.bg_highlight),
        "TokyoNightDay faint"
    );
    assert_eq!(
        palette.subtle,
        canonical(expected.fg_dark),
        "TokyoNightDay subtle"
    );
    assert_eq!(
        palette.surface,
        canonical(expected.bg_highlight),
        "TokyoNightDay surface"
    );
    assert_eq!(
        palette.surface_alt,
        canonical(expected.bg_highlight),
        "TokyoNightDay surface_alt"
    );
    assert_eq!(
        palette.accent,
        canonical(expected.teal),
        "TokyoNightDay accent"
    );
    assert_eq!(palette.info, canonical(expected.blue), "TokyoNightDay info");
    assert_eq!(
        palette.success,
        canonical(expected.green),
        "TokyoNightDay success"
    );
    assert_eq!(
        palette.warning,
        canonical(expected.yellow),
        "TokyoNightDay warning"
    );
    assert_eq!(
        palette.error,
        canonical(expected.red),
        "TokyoNightDay error"
    );
    assert_eq!(
        palette.user,
        canonical(expected.magenta),
        "TokyoNightDay user"
    );
    assert_eq!(
        palette.assistant,
        canonical(expected.magenta),
        "TokyoNightDay assistant"
    );
    assert_eq!(
        palette.tool,
        canonical(expected.purple),
        "TokyoNightDay tool"
    );

    let heading = [
        expected.blue,
        expected.red,
        expected.orange,
        expected.yellow,
        expected.green,
        expected.teal,
        expected.magenta,
    ];
    for (level, color) in heading.into_iter().enumerate() {
        assert_eq!(
            palette.markdown.heading[level],
            canonical(color),
            "TokyoNightDay heading[{level}]"
        );
    }

    let markdown = palette.markdown;
    assert_eq!(markdown.link, canonical(expected.magenta));
    assert_eq!(markdown.link_url, canonical(expected.blue));
    assert_eq!(markdown.quote, canonical(expected.magenta));
    assert_eq!(markdown.list_marker, canonical(expected.teal));
    assert_eq!(markdown.emphasis, canonical(expected.red));
    assert_eq!(markdown.inline_code, canonical(expected.green));
    assert_eq!(markdown.code_keyword, canonical(expected.purple));
    assert_eq!(markdown.code_type, canonical(expected.yellow));
    assert_eq!(markdown.code_function, canonical(expected.blue));
    assert_eq!(markdown.code_variable, canonical(expected.fg));
    assert_eq!(markdown.code_constant, canonical(expected.orange));
    assert_eq!(markdown.code_string, canonical(expected.green));
    assert_eq!(markdown.code_number, canonical(expected.orange));
    assert_eq!(markdown.code_operator, canonical(expected.cyan));
    assert_eq!(markdown.code_punctuation, canonical(expected.comment));
    assert_eq!(markdown.code_comment, canonical(expected.comment));

    assert_eq!(palette.diff_context, None, "TokyoNightDay context surface");
}

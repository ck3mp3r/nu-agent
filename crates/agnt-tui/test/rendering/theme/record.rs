//! The palette record a surface hands the runtime: the canonical palette's
//! semantic slots, in the shape a plugin's `agent-config` answers.

use agnt_render::{Color, Palette, ThemeName};
use nu_protocol::{Span, Value};

use crate::rendering::theme::palette_value;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN a palette is serialized, THE record SHALL name every semantic slot the
/// palette carries, each as its rgb triple, and SHALL answer the slot an unset
/// context surface leaves empty.
#[test]
fn test_rendering_theme_record_names_every_palette_slot() -> Result<()> {
    // -- Setup & Fixtures
    let palette = ThemeName::Dracula.resolve();

    // -- Exec
    let record = palette_value(&palette);

    // -- Check
    let record = record.as_record()?;
    let names: Vec<&str> = record.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "bg",
            "fg",
            "muted",
            "faint",
            "subtle",
            "surface",
            "surface_alt",
            "accent",
            "info",
            "success",
            "warning",
            "error",
            "user",
            "assistant",
            "tool",
            "markdown",
            "diff_add",
            "diff_remove",
            "diff_context",
        ],
        "every semantic slot must be named, in palette order"
    );
    assert_eq!(
        record.get("bg"),
        Some(&rgb(palette.bg)),
        "a slot must serialize as its rgb triple"
    );
    assert_eq!(
        record.get("diff_context"),
        Some(&Value::nothing(Span::unknown())),
        "a palette with no context surface must serialize no color"
    );
    Ok(())
}

/// WHEN a palette's context surface is set, THE record SHALL carry that color:
/// the slot is optional, not always empty.
#[test]
fn test_rendering_theme_record_carries_the_optional_context_surface() -> Result<()> {
    // -- Setup & Fixtures: a palette whose context surface is set.
    let mut palette: Palette = ThemeName::Nord.resolve();
    palette.diff_context = Some(Color { r: 1, g: 2, b: 3 });

    // -- Exec
    let record = palette_value(&palette);

    // -- Check
    assert_eq!(
        record.as_record()?.get("diff_context"),
        Some(&rgb(Color { r: 1, g: 2, b: 3 })),
        "a set context surface must serialize its color"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// One canonical color as the rgb triple a plugin reads.
fn rgb(color: Color) -> Value {
    Value::test_list(vec![
        Value::test_int(i64::from(color.r)),
        Value::test_int(i64::from(color.g)),
        Value::test_int(i64::from(color.b)),
    ])
}

// endregion: --- Test Support

//! The display context: the viewport width and the resolved palette a plugin's
//! render reads, and the two `agent-config` settings relayed from it.
//!
//! The palette is opaque data here: the context stores the `Value` a surface
//! serialized, so these cases hand it one and read the same one back.

use nu_protocol::{Signals, Span, Value, record};

use crate::config::PluginConfig;
use crate::plugin::{DisplayContext, EmbeddedEngine, HostServices};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The palette record a surface serializes: two semantic slots, each as RGB.
fn palette() -> Value {
    Value::test_record(record! {
        "bg" => rgb(24, 24, 37),
        "fg" => rgb(205, 214, 244),
    })
}

/// A palette record distinct from [`palette`].
fn other_palette() -> Value {
    Value::test_record(record! { "bg" => rgb(255, 255, 255) })
}

/// One rgb triple.
fn rgb(r: i64, g: i64, b: i64) -> Value {
    Value::test_list(vec![
        Value::test_int(r),
        Value::test_int(g),
        Value::test_int(b),
    ])
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the surface sets the width and the palette, THE DisplayContext SHALL
/// answer exactly those values; WHEN it sets them again, THE context SHALL answer
/// the new ones — the handle shares one cell, so every clone reads it.
#[test]
fn test_plugin_host_display_context_round_trips_width_and_palette() -> Result<()> {
    // -- Setup & Fixtures
    let display = DisplayContext::new(80, palette());
    let shared = display.clone();

    // -- Exec
    display.set_width(120);
    display.set_palette(other_palette());

    // -- Check
    assert_eq!(
        shared.width(),
        120,
        "a clone must read the width the handle was given"
    );
    assert_eq!(
        shared.palette(),
        other_palette(),
        "a clone must read the palette the handle was given"
    );
    Ok(())
}

/// WHEN nothing has set the width or the palette, THE DisplayContext SHALL answer
/// a width of zero and no palette: a session whose surface never published has
/// published nothing.
#[test]
fn test_plugin_host_display_context_defaults_to_nothing_published() -> Result<()> {
    // -- Setup & Fixtures
    let display = DisplayContext::default();

    // -- Exec
    let width = display.width();
    let palette = display.palette();

    // -- Check
    assert_eq!(width, 0, "an unpublished width must read as zero");
    assert_eq!(
        palette,
        Value::nothing(Span::unknown()),
        "an unpublished palette must read as nothing"
    );
    Ok(())
}

/// WHEN a plugin runs `agent-config`, THE record SHALL carry `terminal-width` and
/// `palette` equal to the context's current values, both in the whole read and in
/// the field read.
#[tokio::test]
async fn test_plugin_host_agent_config_reads_the_display_context() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let display = DisplayContext::new(132, palette());
    let engine = EmbeddedEngine::new(
        temp.path(),
        Signals::empty(),
        HostServices::new(
            PluginConfig::default(),
            display.clone(),
            temp.path().join("agents"),
        ),
    )?;

    // -- Exec
    let all = engine.eval_script("agent-config").await?;
    let width = engine.eval_script("agent-config terminal-width").await?;
    let read_palette = engine.eval_script("agent-config palette").await?;

    // -- Check
    let all = all.as_record()?;
    assert_eq!(
        all.get("terminal-width")
            .and_then(|value| value.as_int().ok()),
        Some(132),
        "the whole read must carry the context's width"
    );
    assert_eq!(
        all.get("palette"),
        Some(&palette()),
        "the whole read must relay the palette verbatim"
    );
    assert_eq!(
        width
            .as_record()?
            .get("terminal-width")
            .and_then(|value| value.as_int().ok()),
        Some(132),
        "a field read must answer the width alone"
    );
    assert_eq!(
        read_palette.as_record()?.get("palette"),
        Some(&palette()),
        "a field read must relay the palette verbatim"
    );
    Ok(())
}

// endregion: --- Tests

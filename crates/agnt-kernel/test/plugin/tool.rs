//! The `redraw` opt-in on a declared tool: a tool whose preview depends on the
//! viewport width declares it, and a tool that declares nothing keeps its preview
//! still.
//!
//! The opt-in is per tool on purpose: declaring `preview` says a card is drawn, and
//! only the tool's own author knows whether that card depends on the width it is
//! drawn into.

use super::PluginManifest;
use crate::test_support::Result;

// region:    --- Fixtures

/// Two tools: one that declares `preview` and opts into `redraw`, and one that
/// declares `preview` and stays still.
const DECLARED: &str = r#"{
    "name": "diagram",
    "version": "0.1.0",
    "capabilities": [],
    "tools": [
        {
            "name": "write_diagram",
            "description": "Write a diagram.",
            "parameters": { "type": "object" },
            "preview": "write_diagram_preview",
            "redraw": true
        },
        {
            "name": "read_diagram",
            "description": "Read a diagram.",
            "parameters": { "type": "object" },
            "preview": "read_diagram_preview"
        }
    ]
}"#;

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a tool record declares `redraw: true`, THE PluginTool SHALL carry
/// `redraw: true`; WHEN a tool record omits `redraw`, THE PluginTool SHALL carry
/// `redraw: false`.
#[test]
fn test_plugin_tool_redraw_defaults_to_false() -> Result<()> {
    // -- Setup & Fixtures
    let manifest = serde_json::from_str::<PluginManifest>(DECLARED)
        .map_err(|error| format!("the declared manifest must parse: {error}"))?;

    // -- Exec
    let writer = manifest
        .tools
        .first()
        .ok_or("the manifest must declare `write_diagram`")?;
    let reader = manifest
        .tools
        .get(1)
        .ok_or("the manifest must declare `read_diagram`")?;

    // -- Check
    assert!(
        writer.redraw,
        "a tool that opts in must carry `redraw: true`"
    );
    assert!(
        !reader.redraw,
        "a tool that declares no `redraw` must carry `redraw: false`"
    );
    assert_eq!(
        reader.preview.as_deref(),
        Some("read_diagram_preview"),
        "declaring a preview without `redraw` must keep the preview"
    );
    Ok(())
}

/// WHEN the manifest round-trips through JSON, THE `redraw` value SHALL survive,
/// and a tool that does not opt in SHALL carry no `redraw` key at all — the flag is
/// absent, not `false`, so a manifest without one round-trips to the text it
/// arrived as.
#[test]
fn test_plugin_tool_redraw_round_trips_through_json() -> Result<()> {
    // -- Setup & Fixtures
    let manifest = serde_json::from_str::<PluginManifest>(DECLARED)
        .map_err(|error| format!("the declared manifest must parse: {error}"))?;

    // -- Exec
    let text = serde_json::to_string(&manifest)
        .map_err(|error| format!("the manifest must serialize: {error}"))?;
    let again = serde_json::from_str::<PluginManifest>(&text)
        .map_err(|error| format!("the serialized manifest must parse: {error}"))?;
    let raw = serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|error| format!("the serialized manifest must be JSON: {error}"))?;

    // -- Check
    assert_eq!(again, manifest, "a round trip must yield the same manifest");
    assert_eq!(
        raw["tools"][0]["redraw"],
        serde_json::json!(true),
        "the round trip must carry the declared `redraw` opt-in"
    );
    assert_eq!(
        raw["tools"][1].get("redraw"),
        None,
        "a tool that does not opt in must carry no `redraw` key"
    );
    Ok(())
}

// endregion: --- Tests

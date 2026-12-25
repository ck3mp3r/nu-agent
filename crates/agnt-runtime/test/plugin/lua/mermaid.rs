//! The Lua twin of `plugins/mermaid`: the manifest the Nushell plugin declares,
//! and the globals the host loads.
//!
//! The manifest parity pin lives here; the declared tool and its preview are in
//! `tool`.

use serde_json::Value;

use crate::plugin::declaration::{DeclarationSource, PluginDeclaration};
use crate::plugin::discovery::discover_plugins;

use super::support::{Result, engine};
use fixtures::{assert_same_text, lua_script, nushell_manifest, plugins_dir};

// region:    --- Modules

#[path = "mermaid/fixtures.rs"]
mod fixtures;

#[path = "mermaid/tool.rs"]
mod tool;

#[path = "mermaid/render.rs"]
mod render;

// endregion: --- Modules

// region:    --- Tests

/// WHEN the Lua backend declares the plugin's `init.lua`, THEN THE manifest SHALL
/// be the one the sibling `mod.nu` declares, field by field: the name, the
/// version, the empty capability list, and the one tool's name, description,
/// preview, redraw and parameters.
#[test]
fn test_plugin_lua_mermaid_manifest_matches_the_nushell_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let engine = engine(std::env::temp_dir().as_path())?;
    let expected = nushell_manifest()?;

    // -- Exec
    let declarations = engine.declare(&lua_script())?;
    let declaration = PluginDeclaration::load(&engine, &lua_script())?;

    // -- Check
    let declared = &declarations.manifest;
    let declared_tools = declared["tools"]
        .as_array()
        .ok_or("the declared manifest must carry a tool list")?;
    let expected_tools = expected["tools"]
        .as_array()
        .ok_or("the Nushell manifest must carry a tool list")?;
    assert_eq!(
        declared_tools.len(),
        1,
        "the plugin declares one tool, got {declared_tools:?}"
    );
    assert_same_text(
        text_of(&declared_tools[0]["description"])?,
        text_of(&expected_tools[0]["description"])?,
    );
    assert_eq!(
        without_description(declared)?,
        without_description(&expected)?,
        "every manifest field the description does not carry must equal the Nushell twin's"
    );
    let checked = declaration.manifest();
    assert_eq!(checked.name, "mermaid");
    assert_eq!(checked.version, "0.1.0");
    assert!(
        checked.capabilities.is_empty(),
        "the plugin declares no capability, got {:?}",
        checked.capabilities
    );
    let tool = checked
        .tools
        .first()
        .ok_or("the checked manifest must carry the one declared tool")?;
    assert_eq!(tool.name, "render_mermaid");
    assert_eq!(tool.preview.as_deref(), Some("render_mermaid_preview"));
    assert!(
        tool.redraw,
        "the preview follows the viewport's width, so the host redraws it"
    );
    Ok(())
}

/// WHEN the host discovers the shipped plugin directory on a plugin-lua build,
/// THEN THE mermaid directory SHALL be one of the plugins it finds: discovery
/// reads the backend's own entry script, so the twin is the one it loads.
#[test]
fn test_plugin_lua_mermaid_is_one_of_the_discovered_plugins() -> Result<()> {
    // -- Setup & Fixtures
    let shipped = plugins_dir();

    // -- Exec
    let discovered = discover_plugins(&shipped);

    // -- Check
    assert!(
        discovered
            .iter()
            .filter_map(|path| path.file_name())
            .any(|name| name == "mermaid"),
        "the mermaid directory must be one of the discovered plugins, got {discovered:?}"
    );
    Ok(())
}

/// WHEN the Lua backend declares the plugin's `init.lua`, THEN THE script SHALL
/// bind no global function beyond the two handlers and the manifest command:
/// every other global counts as a declared command, so a helper that leaked
/// would become one the host can call.
#[test]
fn test_plugin_lua_mermaid_binds_only_the_two_handlers() -> Result<()> {
    // -- Setup & Fixtures
    let engine = engine(std::env::temp_dir().as_path())?;

    // -- Exec
    let declarations = engine.declare(&lua_script())?;

    // -- Check
    assert_eq!(
        declarations.commands,
        vec![
            "plugin_manifest".to_string(),
            "render_mermaid".to_string(),
            "render_mermaid_preview".to_string(),
        ],
        "the script must bind the two handlers, the manifest command, and nothing else"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The text a JSON field holds.
fn text_of(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| format!("the field must be text, got {value}").into())
}

/// `manifest` with its one tool's description blanked, so the remaining fields
/// compare on their own.
fn without_description(manifest: &Value) -> Result<Value> {
    let mut copy = manifest.clone();
    let tool = copy["tools"][0]
        .as_object_mut()
        .ok_or("the declared tool must be a record")?;
    tool.insert("description".to_string(), Value::Null);
    Ok(copy)
}

// endregion: --- Test Support

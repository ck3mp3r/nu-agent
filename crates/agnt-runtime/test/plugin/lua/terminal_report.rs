//! The Lua twin of `plugins/terminal-report`: the manifest the Nushell plugin
//! declares, and the herdr pane reports its handlers issue.
//!
//! The manifest parity pin lives here; the handler reports are in `report`, over
//! the stub herdr `fixtures` writes.

use serde_json::json;

use crate::plugin::declaration::{DeclarationSource, PluginDeclaration};

use super::support::{Result, engine};
use fixtures::{declared_capabilities, lua_script, nushell_capabilities};

// region:    --- Modules

#[path = "terminal_report/fixtures.rs"]
mod fixtures;

#[path = "terminal_report/report.rs"]
mod report;

// endregion: --- Modules

// region:    --- Constants

/// The number of capabilities the plugin declares.
const CAPABILITY_COUNT: usize = 11;

// endregion: --- Constants

// region:    --- Tests

/// WHEN the Lua backend declares the plugin's `init.lua`, THEN THE manifest SHALL
/// be the one the sibling `mod.nu` declares, and every declared capability SHALL
/// name a handler the script defines.
#[test]
fn test_plugin_lua_terminal_report_manifest_matches_the_nushell_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let engine = engine(std::env::temp_dir().as_path())?;

    // -- Exec
    let declarations = engine.declare(&lua_script())?;
    let declaration = PluginDeclaration::load(&engine, &lua_script())?;

    // -- Check
    let manifest = &declarations.manifest;
    let record = manifest
        .as_object()
        .ok_or_else(|| format!("the declared manifest must be a record, got {manifest}"))?;
    let mut keys: Vec<&str> = record.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["capabilities", "name", "tools", "version"],
        "the manifest must carry the four keys the Nushell plugin declares"
    );
    assert_eq!(manifest["name"], json!("terminal-report"));
    assert_eq!(manifest["version"], json!("0.1.0"));
    assert_eq!(
        manifest["tools"],
        json!([]),
        "the plugin declares no tool, so the catalog gains no entry from it"
    );
    let capabilities = declared_capabilities(manifest)?;
    assert_eq!(
        capabilities,
        nushell_capabilities()?,
        "the capabilities must be the ones the Nushell twin declares, in order"
    );
    for capability in &capabilities {
        assert!(
            declarations.commands.contains(capability),
            "the script must define the handler `{capability}`, got {:?}",
            declarations.commands
        );
    }
    let checked = declaration.manifest();
    assert_eq!(
        checked.capabilities.len(),
        CAPABILITY_COUNT,
        "the checked manifest must carry every capability the Nushell plugin declares"
    );
    assert!(
        checked.tools.is_empty() && checked.commands.is_empty(),
        "the plugin declares neither a tool nor a command"
    );
    Ok(())
}

// endregion: --- Tests

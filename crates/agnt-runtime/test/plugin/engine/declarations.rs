//! The declaration the engine hands the host: the script path a plugin's `use`
//! resolves against, the JSON the declaration module reads, and the records that
//! have none.

use crate::plugin::HostServices;
use crate::plugin::engine::EngineError;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// A `plugin_manifest` record that has no JSON form must fail its plugin's load:
/// the host registers a declaration the JSON boundary carries, and nothing else.
#[test]
fn test_plugin_engine_declarations_reject_a_record_without_a_json_form() -> Result<()> {
    // -- Setup & Fixtures: a manifest carrying a binary value, which JSON has no
    // form for.
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("mod.nu");
    std::fs::write(
        &script,
        "def plugin_manifest [] {\n    { name: 'broken', version: '0.1.0', capabilities: [], tools: [], stamp: 0x[00] }\n}\n",
    )?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let loaded = engine.declarations(&script);

    // -- Check
    assert!(
        matches!(loaded, Err(EngineError::Eval(_))),
        "a manifest the JSON boundary cannot carry must fail the load: {loaded:?}"
    );
    Ok(())
}

/// A plugin is loaded from its own path, never from a bare string: the script's
/// `use` of a sibling file resolves in the plugin's directory, which is not the
/// session's cwd, so a parse that resolved it against the cwd would find nothing.
#[test]
fn test_plugin_engine_declarations_resolve_a_sibling_use() -> Result<()> {
    // -- Setup & Fixtures: the engine's cwd is not the plugin's directory, so a
    // parse that resolved `use helpers.nu` against the cwd would find nothing.
    let temp = tempfile::tempdir()?;
    let cwd = temp.path().join("cwd");
    let plugin = temp.path().join("plugins/greeter");
    std::fs::create_dir_all(&cwd)?;
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("helpers.nu"),
        "export def declared_name [] { 'greeter' }\nexport def declared_version [] { '0.1.0' }\n",
    )?;
    let script = plugin.join("mod.nu");
    std::fs::write(
        &script,
        "use helpers.nu *\n\ndef plugin_manifest [] {\n    {\n        name: (declared_name)\n        version: (declared_version)\n        capabilities: []\n        tools: []\n    }\n}\n",
    )?;
    let engine = EmbeddedEngine::new(&cwd, HostServices::default())?;

    // -- Exec
    let declarations = engine.declarations(&script)?;

    // -- Check
    let Some(manifest) = declarations.manifest.as_object() else {
        return Err("the manifest must be a JSON record".into());
    };
    assert_eq!(
        manifest.get("name").and_then(|value| value.as_str()),
        Some("greeter"),
        "the manifest's name must come from the plugin directory's helper"
    );
    assert_eq!(
        manifest.get("version").and_then(|value| value.as_str()),
        Some("0.1.0"),
        "every export of the sibling helper must resolve"
    );
    assert!(
        declarations
            .commands
            .iter()
            .any(|command| command == "plugin_manifest"),
        "the commands the script defines must still be listed"
    );
    Ok(())
}

// endregion: --- Tests

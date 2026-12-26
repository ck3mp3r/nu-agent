//! The Lua backend's declaration face: a plugin's `init.lua` declares its manifest
//! and its commands, and the declaration layer reads both.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::plugin::declaration::{DeclarationError, DeclarationSource, PluginDeclaration};
use crate::plugin::discovery::MOD_SCRIPT;
use crate::plugin::host::HostServices;
use crate::plugin::lua::LuaEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The two greeter fixtures: the Nushell script and its Lua twin. Both declare
/// the one recorded manifest [`greeter_manifest`] returns.
const GREETER_SCRIPTS: [&str; 2] = [
    "test/plugin/fixtures/plugins/tools/greeter/mod.nu",
    "test/plugin/fixtures/plugins/tools/greeter/init.lua",
];

/// The record the greeter fixtures declare, as JSON.
fn greeter_manifest() -> Value {
    let greet = json!({
        "name": "greet",
        "description": "Greet someone by name.",
        "parameters": {
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "The name to greet.",
                },
            },
            "required": ["name"],
        },
    });
    let add = json!({
        "name": "add",
        "description": "Add two integers.",
        "parameters": {
            "type": "object",
            "properties": {
                "x": { "type": "integer" },
                "y": { "type": "integer" },
            },
            "required": ["x", "y"],
        },
    });
    json!({
        "name": "greeter",
        "version": "0.1.0",
        "capabilities": [],
        "tools": [greet, add],
    })
}

/// The plugin directory a test writes its script into, with the script's
/// backend subtree created.
fn plugin_dir(temp: &tempfile::TempDir, dir: &str) -> Result<PathBuf> {
    let path = temp.path().join(dir);
    let script = path.join(MOD_SCRIPT);
    if let Some(parent) = script.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(path)
}

/// An engine over a scratch directory: the engine reads the script's path.
fn engine(cwd: &Path) -> Result<LuaEngine> {
    Ok(LuaEngine::new(cwd, HostServices::default())?)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a plugin's `init.lua` calls `plugin_manifest` and defines two commands,
/// THEN THE declaration SHALL carry that manifest and both command names.
#[test]
fn test_plugin_lua_declare_reads_the_manifest_and_the_commands() -> Result<()> {
    // -- Setup & Fixtures
    let script = Path::new(GREETER_SCRIPTS[1]);
    let engine = engine(std::env::temp_dir().as_path())?;

    // -- Exec
    let declarations = engine.declare(script)?;

    // -- Check
    assert_eq!(
        declarations.manifest,
        greeter_manifest(),
        "the declared manifest table must survive the conversion"
    );
    let commands: Vec<&str> = declarations.commands.iter().map(String::as_str).collect();
    assert_eq!(
        commands,
        vec!["add", "greet", "plugin_manifest"],
        "the commands must be the functions the script defines"
    );
    Ok(())
}

/// WHEN a plugin's `init.lua` never calls `plugin_manifest`, THEN THE load SHALL
/// fail naming the missing manifest declaration.
#[test]
fn test_plugin_lua_declare_rejects_a_script_without_a_manifest_call() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = plugin_dir(&temp, "plugins/silent")?.join(MOD_SCRIPT);
    std::fs::write(&script, "function greet(name)\n    return name\nend\n")?;
    let engine = engine(temp.path())?;

    // -- Exec
    let failure = engine
        .declare(&script)
        .err()
        .ok_or("a script that declares no manifest must not declare")?;

    // -- Check
    let DeclarationError::Script { path, message } = failure else {
        return Err(format!("the refusal must name the script, got {failure:?}").into());
    };
    assert_eq!(path, script.display().to_string());
    assert!(
        message.contains("`plugin_manifest`"),
        "the failure must name the missing manifest declaration, got {message}"
    );
    Ok(())
}

/// WHEN the declared table is loaded as a plugin declaration, THEN THE manifest
/// SHALL carry the declared identity and one tool per declared entry.
#[test]
fn test_plugin_lua_declaration_round_trips_through_the_declaration_load() -> Result<()> {
    // -- Setup & Fixtures
    let script = Path::new(GREETER_SCRIPTS[1]);
    let engine = engine(std::env::temp_dir().as_path())?;

    // -- Exec
    let declaration = PluginDeclaration::load(&engine, script)?;
    let manifest = declaration.manifest();

    // -- Check
    assert_eq!(manifest.name, "greeter");
    assert_eq!(manifest.version, "0.1.0");
    let names: Vec<&str> = manifest
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["greet", "add"],
        "two declared tools must become two plugin tools"
    );
    Ok(())
}

/// WHEN a manifest lacks a required field, THEN THE load SHALL fail naming that
/// field.
#[test]
fn test_plugin_lua_declaration_rejects_a_missing_field() -> Result<()> {
    // -- Setup & Fixtures: a manifest with no `version`.
    let temp = tempfile::tempdir()?;
    let script = plugin_dir(&temp, "plugins/nameless")?.join(MOD_SCRIPT);
    std::fs::write(
        &script,
        "plugin_manifest({ name = \"greeter\", capabilities = {}, tools = {} })\n",
    )?;
    let engine = engine(temp.path())?;

    // -- Exec
    let error = PluginDeclaration::load(&engine, &script)
        .err()
        .ok_or("a manifest with no `version` must not load")?;

    // -- Check
    assert!(
        matches!(&error, DeclarationError::Field { field, .. } if *field == "version"),
        "the failure must name the missing field; got {error}"
    );
    Ok(())
}

/// WHEN a manifest names a capability the kernel does not know, THEN THE load
/// SHALL fail with the unknown capability.
#[test]
fn test_plugin_lua_declaration_rejects_an_unknown_capability() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = plugin_dir(&temp, "plugins/telepath")?.join(MOD_SCRIPT);
    std::fs::write(
        &script,
        "plugin_manifest({\n    name = \"greeter\",\n    version = \"0.1.0\",\n    capabilities = { \"telepathy\" },\n    tools = {},\n})\n",
    )?;
    let engine = engine(temp.path())?;

    // -- Exec
    let error = PluginDeclaration::load(&engine, &script)
        .err()
        .ok_or("a manifest declaring `telepathy` must not load")?;

    // -- Check
    assert!(
        matches!(error, DeclarationError::Capability(_)),
        "the failure must be the unknown capability; got {error}"
    );
    Ok(())
}

/// The two greeter fixtures declare the one recorded manifest: the Lua script
/// the backend reads here, and the Nushell script it mirrors. The recorded
/// record is the parity seed the two backends are compared against.
#[test]
fn test_plugin_lua_declare_manifest_matches_the_nushell_greeter() -> Result<()> {
    // -- Setup & Fixtures
    let expected = greeter_manifest();
    let engine = engine(std::env::temp_dir().as_path())?;

    // -- Exec & Check
    for script in GREETER_SCRIPTS {
        let script = Path::new(script);
        assert!(
            script.exists(),
            "the greeter fixture {} must exist",
            script.display()
        );
        let Some(name) = script.file_name().and_then(|name| name.to_str()) else {
            return Err(format!("{} must name a plugin script", script.display()).into());
        };
        if name != MOD_SCRIPT {
            continue;
        }
        let declarations = engine.declare(script)?;
        assert_eq!(
            declarations.manifest,
            expected,
            "{} must declare the recorded greeter manifest",
            script.display()
        );
    }
    Ok(())
}

// endregion: --- Tests

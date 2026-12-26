//! The Lua state's `package.path`: the plugin's own directory is rooted at the
//! module search path when the state is built, so `require` finds a sibling
//! module beside the entry script.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mlua::{Lua, Table};
use serde_json::json;

use crate::plugin::declaration::{DeclarationError, DeclarationSource};
use crate::plugin::engine::EvalClass;
use crate::plugin::host::HostServices;

use super::bridges::{BridgeHost, InterruptCell};
use super::script::ScriptState;
use super::support::{self, CaptureSink, Result, engine};

// region:    --- Fixtures

/// A script whose command answers the state's `package.path`.
const PATH_SCRIPT: &str = r#"
function path()
    return package.path
end
"#;

/// The committed split plugin: its entry script requires its sibling module.
fn split_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures/plugins/lua-split/init.lua")
}

/// The committed package plugin: its entry script requires a file module, a
/// directory package and that package's dotted submodule.
fn package_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures/plugins/lua-package/init.lua")
}

/// The `package.path` a fresh Lua state carries.
fn default_package_path() -> Result<String> {
    package_path(&Lua::new())
}

/// The `package.path` `lua` carries.
fn package_path(lua: &Lua) -> Result<String> {
    let package: Table = lua.globals().get("package")?;
    Ok(package.get::<String>("path")?)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the engine builds the resident state for a plugin in `<dir>`, THEN
/// `package.path` SHALL carry both `?.lua` and `?/init.lua` templates rooted at
/// `<dir>` ahead of the inherited default, added once for the engine.
#[tokio::test]
async fn test_plugin_lua_package_path_roots_the_state_at_the_plugin_directory() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = support::write_script(
        &temp,
        "pathfinder",
        &support::script("pathfinder", PATH_SCRIPT),
    )?;
    let plugin_dir = script
        .parent()
        .ok_or("the written script must sit in a plugin directory")?;
    let engine = super::support::declared(engine(temp.path())?, &script)?;
    let expected = format!(
        "{};{};{}",
        plugin_dir.join("?.lua").display(),
        plugin_dir.join("?").join("init.lua").display(),
        default_package_path()?
    );

    // -- Exec
    let first = engine
        .eval_command("path", json!({}), EvalClass::Tool)
        .await?;
    let second = engine
        .eval_command("path", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        first,
        json!(expected),
        "the plugin's two templates must lead the inherited default, `?.lua` first"
    );
    assert_eq!(
        second, first,
        "a later call must not prepend the templates a second time"
    );
    Ok(())
}

/// WHEN a plugin's entry script requires a file module, a directory package by
/// bare name and that package's dotted submodule, THEN each SHALL load from the
/// plugin's directory, and the declaration SHALL record the three markers as
/// the manifest's capabilities.
#[tokio::test]
async fn test_plugin_lua_package_path_resolves_a_directory_package_and_its_dotted_submodule()
-> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = package_script();
    let engine = engine(temp.path())?;

    // -- Exec
    let declarations = engine.declare(&script)?;
    let loaded = engine
        .eval_command("sequence_draw_loaded", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        declarations.manifest["capabilities"],
        json!(["file", "dir", "part"]),
        "a file module, a directory package and its dotted submodule must all load"
    );
    assert_eq!(
        loaded,
        json!(true),
        "the dotted submodule must be recorded under `package.loaded`"
    );
    Ok(())
}

/// WHEN a plugin's entry script requires a sibling module, THEN the state SHALL
/// load it from the plugin's directory, and the declaration SHALL record the
/// fixture's manifest and command set with the sibling's code loaded.
#[tokio::test]
async fn test_plugin_lua_package_path_resolves_a_sibling_module() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = split_script();
    let engine = engine(temp.path())?;

    // -- Exec
    let declarations = engine.declare(&script)?;
    let answer = engine
        .eval_command("layout_label", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        declarations.manifest,
        json!({
            "name": "lua-split",
            "version": "0.1.0",
            "capabilities": [],
            "tools": [{
                "name": "layout_label",
                "description": "Answer the label the sibling module builds.",
                "parameters": {
                    "type": "object",
                    "properties": [],
                },
            }],
        }),
        "the declaration must carry the manifest the fixture writes"
    );
    assert_eq!(
        declarations.commands,
        vec!["layout_label".to_string(), "plugin_manifest".to_string()],
        "the commands must be the functions the script defines"
    );
    assert_eq!(
        answer,
        json!("sibling module"),
        "the tool must answer through the sibling module the entry script required"
    );
    Ok(())
}

/// WHEN the sibling module raises before the manifest call, THEN THE `declare`
/// failure SHALL name the sibling's chunk in its message.
#[test]
fn test_plugin_lua_package_path_names_the_sibling_chunk_when_it_raises() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("plugins").join("splitting");
    std::fs::create_dir_all(&dir)?;
    let broken = dir.join("broken.lua");
    std::fs::write(&broken, "error(\"the sibling is broken\")\n")?;
    let script = dir.join("init.lua");
    std::fs::write(
        &script,
        "local sibling = require(\"broken\")\nplugin_manifest({ name = \"splitting\", version = \"0.1.0\", capabilities = {}, tools = {} })\n",
    )?;
    let engine = engine(temp.path())?;

    // -- Exec
    let failure = engine
        .declare(&script)
        .err()
        .ok_or("a sibling module that raises must fail the declaration")?;

    // -- Check
    let DeclarationError::Script { path, message } = failure else {
        return Err(format!("the refusal must name the script, got {failure:?}").into());
    };
    assert_eq!(path, script.display().to_string());
    assert!(
        message.contains("broken.lua:1"),
        "the failure must name the sibling module's chunk, got {message}"
    );
    assert!(
        message.contains("the sibling is broken"),
        "the failure must carry the sibling module's own error text, got {message}"
    );
    Ok(())
}

/// WHEN a state is built with no plugin directory handed, THEN `package.path`
/// SHALL stay the inherited default, unchanged.
#[test]
fn test_plugin_lua_package_path_keeps_the_inherited_path_without_a_directory() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = BridgeHost {
        services: HostServices::default(),
        sink: Arc::new(CaptureSink::new()),
        cwd: temp.path().to_path_buf(),
        interrupt: InterruptCell::new(),
        plugin_dir: None,
    };
    let source = support::script("plain", "");

    // -- Exec
    let state = ScriptState::build(&host, &source, "plain")?;

    // -- Check
    assert_eq!(
        package_path(state.lua())?,
        default_package_path()?,
        "a state with no plugin directory must keep the inherited package.path"
    );
    Ok(())
}

// endregion: --- Tests

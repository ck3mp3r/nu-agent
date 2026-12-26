//! The engines the teams tests declare the plugin on: the shipped script, the
//! script with a probe on its tail, and the plain module script.

use std::path::Path;

use serde_json::json;

use crate::config::PluginConfig;
use crate::plugin::engine::EngineError;
use crate::plugin::lua::LuaEngine;
use crate::plugin::{DisplayContext, HostServices};

use super::super::super::support::{Result, declared, engine};
use super::paths::lua_script;

// region:    --- Fixtures

/// An engine over `cwd` that has declared the shipped teams script.
pub(crate) fn teams_engine(cwd: &Path) -> Result<LuaEngine> {
    declared(engine(cwd)?, &lua_script())
}

/// The plugin configuration a test reads: `a2a-enabled` is the one setting the
/// team guard consults.
pub(crate) fn config_a2a(enabled: bool) -> PluginConfig {
    PluginConfig {
        a2a_enabled: Some(enabled),
        ..PluginConfig::default()
    }
}

/// An engine over `cwd` that has declared the shipped teams script, whose bridges
/// read `config` and the persona slugs of `agents`.
pub(crate) fn teams_engine_with(
    cwd: &Path,
    config: PluginConfig,
    agents: &Path,
) -> Result<LuaEngine> {
    let services = HostServices::new(config, DisplayContext::new(100, json!(null)), agents);
    declared(LuaEngine::new(cwd, services)?, &lua_script())
}

/// An engine over `temp` that has declared the shipped teams script with `probe`
/// appended to its tail.
///
/// The name fold and the member key are the script's own locals: the host reaches
/// only the globals the manifest names. The probe joins the same chunk, so it
/// calls those locals on the shipped text itself.
pub(crate) fn probe_engine(temp: &tempfile::TempDir, probe: &str) -> Result<LuaEngine> {
    let mut source = std::fs::read_to_string(lua_script())?;
    source.push('\n');
    source.push_str(probe);
    module_engine(temp, &source)
}

/// An engine over `temp` that has declared `source` as one plugin's entry script,
/// beside the plugin's own Lua modules, where `require` finds them.
pub(crate) fn module_engine(temp: &tempfile::TempDir, source: &str) -> Result<LuaEngine> {
    let dir = temp.path().join("plugins/probe");
    std::fs::create_dir_all(&dir)?;
    copy_modules(&dir)?;
    let script = dir.join("init.lua");
    std::fs::write(&script, source)?;
    declared(engine(temp.path())?, &script)
}

/// Copy every Lua module of the shipped plugin into `dir`, the directory the
/// composed entry script sits in.
fn copy_modules(dir: &Path) -> Result<()> {
    let source = lua_script()
        .parent()
        .ok_or("the entry script has a directory")?
        .to_path_buf();
    for entry in std::fs::read_dir(source)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "lua")
            && path.is_file()
            && let Some(name) = path.file_name()
        {
            std::fs::copy(&path, dir.join(name))?;
        }
    }
    Ok(())
}

/// The sentence a script raised with `error`, taken from the engine's own
/// failure: the engine's wrapper, the Lua runtime's `runtime error:` lead-in,
/// the sentence, and then nothing the script wrote — only the runtime's
/// traceback of the raising call.
pub(crate) fn raised_sentence(failure: &EngineError) -> Result<String> {
    let text = failure.to_string();
    let rest = text
        .strip_prefix("the plugin did not evaluate: runtime error: ")
        .ok_or_else(|| format!("the failure must be the script's own, got `{text}`"))?;
    let sentence = rest.split('\n').next().unwrap_or_default();
    if !rest[sentence.len()..].starts_with("\nstack traceback:\n") {
        return Err(format!("nothing the script wrote may follow the sentence: {rest:?}").into());
    }
    Ok(sentence.to_string())
}

// endregion: --- Fixtures

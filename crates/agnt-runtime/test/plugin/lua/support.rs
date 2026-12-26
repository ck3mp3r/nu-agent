//! Shared fixtures for the Lua backend's tests: a plugin script on disk, an
//! engine that declared it, and a log sink that captures the lines a script
//! writes.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::plugin::declaration::DeclarationSource;
use crate::plugin::discovery::MOD_SCRIPT;
use crate::plugin::host::{HostServices, LogSink};
use crate::plugin::lua::LuaEngine;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// Write `source` as one plugin's script under `temp`, and answer the script's
/// own path.
pub(super) fn write_script(temp: &tempfile::TempDir, name: &str, source: &str) -> Result<PathBuf> {
    let dir = temp.path().join("plugins").join(name);
    let script = dir.join(MOD_SCRIPT);
    if let Some(parent) = script.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&script, source)?;
    Ok(script)
}

/// An engine over `cwd` with the host's production services.
pub(super) fn engine(cwd: &Path) -> Result<LuaEngine> {
    Ok(LuaEngine::new(cwd, HostServices::default())?)
}

/// `engine`, having declared `script`: every command the script defines is then
/// callable on it.
pub(super) fn declared(engine: LuaEngine, script: &Path) -> Result<LuaEngine> {
    engine.declare(script)?;
    Ok(engine)
}

/// A script that declares `name` with no capability, then runs `body`.
pub(super) fn script(name: &str, body: &str) -> String {
    format!(
        "plugin_manifest({{ name = \"{name}\", version = \"0.1.0\", capabilities = {{}}, tools = {{}} }})\n{body}"
    )
}

// endregion: --- Fixtures

// region:    --- CaptureSink

/// A sink that keeps every line a script logged, with its level.
///
/// The buffer is one test's own, reached through a clone of the shared handle:
/// the capture needs no process-global `log` logger, so parallel tests cannot
/// steal it and the outcome does not depend on test ordering.
#[derive(Clone)]
pub(super) struct CaptureSink {
    lines: Arc<Mutex<Vec<(log::Level, String)>>>,
}

impl CaptureSink {
    pub(super) fn new() -> Self {
        Self {
            lines: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// The records the sink received, in the order they arrived.
    pub(super) fn records(&self) -> Vec<(log::Level, String)> {
        self.lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl LogSink for CaptureSink {
    fn record_log(&self, level: log::Level, message: &str) {
        self.lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((level, message.to_string()));
    }
}

// endregion: --- CaptureSink

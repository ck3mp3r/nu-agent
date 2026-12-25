//! Plugin discovery: the plugin directories one plugin directory holds.
//!
//! Discovery is by convention, not by config: every subdirectory of the plugin
//! directory that holds one plugin script is one plugin, and the plugin's own
//! manifest declares its name. A subdirectory without that script is not a plugin
//! and is skipped; an absent plugin directory holds no plugins. Neither is an
//! error.
//!
//! The script's name is the backend's: `mod.nu` under the Nushell backend, and
//! the Lua backend's own entry script.

// region:    --- Modules

use std::path::{Path, PathBuf};

// endregion: --- Modules

// region:    --- Types

/// The script every plugin directory declares itself in.
#[cfg(feature = "plugin-nu")]
pub(crate) const MOD_SCRIPT: &str = "mod.nu";

/// The script every plugin directory declares itself in, under the Lua backend.
#[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
pub(crate) const MOD_SCRIPT: &str = "init.lua";

// endregion: --- Types

// region:    --- Functions

/// Every plugin directory under `dir`, sorted by name.
///
/// A plugin directory is a subdirectory holding a [`MOD_SCRIPT`]. Discovery is
/// fail-open: a subdirectory without one is skipped silently, and a `dir` that
/// does not exist yields no plugins rather than an error.
pub(crate) fn discover_plugins(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut plugins: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.join(MOD_SCRIPT).is_file())
        .collect();
    plugins.sort();
    plugins
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/plugin/discovery.rs"]
mod discovery_test;

// endregion: --- Tests

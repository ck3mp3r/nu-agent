//! The `[plugins]` table: where a session discovers its plugins, and the
//! deadline one lifecycle handler is bounded by.
//!
//! The table is plain data. [`PluginsConfig::resolve_dir`] turns it into the
//! directory the host scans for plugin subdirectories, and the host bounds each
//! handler's evaluation with [`PluginsConfig::exec_timeout`] over the built-in
//! default.

// region:    --- Modules

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

// endregion: --- Modules

// region:    --- Types

/// The `[plugins]` table as written in config.toml.
///
/// A plugin is a subdirectory of [`Self::path`] holding its own `mod.nu`, and the
/// plugin's own manifest declares its name, so no entry names one here.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginsConfig {
    /// The directory holding one subdirectory per plugin. Relative to the config
    /// directory, or absolute. `None` = the config directory's own `plugins`
    /// subdirectory.
    #[serde(default)]
    pub path: Option<String>,

    /// Wall-clock bound one plugin lifecycle handler may take, in milliseconds.
    /// `None` = the built-in default (`defaults::PLUGIN_EXEC_TIMEOUT_MS`).
    #[serde(default)]
    pub exec_timeout: Option<u64>,
}

// endregion: --- Types

// region:    --- PluginsConfig

impl PluginsConfig {
    /// The plugin directory: `override_path` — the `--plugin-path` flag or
    /// `AGENT_PLUGIN_PATH`, both of which outrank the file — else [`Self::path`],
    /// else the config directory's own `plugins` subdirectory.
    ///
    /// A relative path joins `config_dir`; an absolute one is kept as written.
    pub(crate) fn resolve_dir(&self, config_dir: &Path, override_path: Option<&str>) -> PathBuf {
        let declared = override_path
            .or(self.path.as_deref())
            .filter(|path| !path.is_empty());
        match declared {
            Some(path) if Path::new(path).is_absolute() => PathBuf::from(path),
            Some(path) => config_dir.join(path),
            None => config_dir.join(DEFAULT_PLUGIN_DIR),
        }
    }
}

// endregion: --- PluginsConfig

// region:    --- Support

/// The config directory's own plugin directory, used when [`PluginsConfig::path`]
/// sets none.
const DEFAULT_PLUGIN_DIR: &str = "plugins";

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/config/plugin.rs"]
mod plugin_test;

// endregion: --- Tests

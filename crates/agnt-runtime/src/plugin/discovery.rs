//! Plugin discovery: the plugin directories one plugin directory holds.
//!
//! Discovery is by convention, not by config: a directory that holds its
//! backend's entry script at its root is one plugin, and the plugin's own manifest
//! declares its name. The walk is recursive: pointed at a directory, it finds
//! every plugin at any depth and never descends into one, so a plugin's own
//! nested entry holders stay its own. A directory without that script is not a
//! plugin and is walked on; an absent plugin directory holds no plugins. Neither
//! is an error.
//!
//! Layout v2 keeps each backend's plugins in its own tree: a plugin lives at
//! `plugins/nu/<plugin>/mod.nu` under the Nushell backend and at
//! `plugins/lua/<plugin>/init.lua` under the Lua backend. The backend tree is the
//! plugin directory's own parent, so the entry script sits at the plugin
//! directory's root and no backend's files sit beside another backend's files.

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

/// Every plugin directory at any depth under `dir`, sorted by path.
///
/// A plugin directory is a directory holding a [`MOD_SCRIPT`] at its root; the
/// walk records it and does not descend into it. Discovery is fail-open: a
/// directory without one is walked on, a directory the walk cannot read is
/// skipped silently, and a `dir` that does not exist yields no plugins rather
/// than an error.
pub(crate) fn discover_plugins(dir: &Path) -> Vec<PathBuf> {
    let mut plugins = Vec::new();
    walk(dir, &mut plugins);
    plugins.sort();
    plugins
}

// endregion: --- Functions

// region:    --- Support

/// Collect the plugin directories `dir` holds into `found`.
///
/// The entry classification reads the directory entry's own file type, which
/// does not follow a symlink: a symlinked directory is neither a plugin nor
/// walked through.
fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(core::result::Result::ok) {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let path = entry.path();
        if path.join(MOD_SCRIPT).is_file() {
            found.push(path);
            continue;
        }
        walk(&path, found);
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/plugin/discovery.rs"]
mod discovery_test;

// endregion: --- Tests

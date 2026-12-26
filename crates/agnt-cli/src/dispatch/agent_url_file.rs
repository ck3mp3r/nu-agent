//! The listening URL an A2A daemon publishes for the teams spawn flow.
//!
//! A spawned member's daemon binds its HTTP server seconds after the pane
//! opens, and it announces the address only in a log line the plugin cannot
//! read. It therefore publishes the base URL it listens on to one file under
//! the cache root, and the spawn flow polls that file and probes the card
//! endpoint while the pane comes up.
//!
//! The root follows the plugin's own ladder (`plugins/nu/teams/state.nu`): the
//! `NU_AGENT_CACHE_HOME` override first, else the XDG cache base. The joined
//! application directory is the plain `nu-agent`, never the `-dev` split of
//! `APP_DIR_NAME`: the plugin joins that one literal name whatever binary wrote
//! the file, so a dev build must publish where the plugin reads.

// region:    --- Modules

use std::path::PathBuf;

use agnt_runtime::config::paths::ENV_CACHE_HOME;
use agnt_runtime::utils::env_map::{EnvMap, process_env};
use agnt_runtime::utils::xdg::{self, XdgError};

use crate::error::{Error, Result};

// endregion: --- Modules

// region:    --- Constants

/// Application directory the plugin joins onto the cache root.
const PLUGIN_APP_DIR: &str = "nu-agent";
/// Subtree the teams plugin owns inside the application directory.
const TEAMS_DIR: &str = "teams";
/// Subtree holding one URL file per member daemon.
const AGENTS_DIR: &str = "agents";
/// Extension of a published URL file.
const URL_FILE_EXT: &str = "url";

// endregion: --- Constants

// region:    --- Types

/// The file one daemon publishes its listening URL to.
///
/// The path is resolved once, at startup; the write replaces any file an
/// earlier generation left, atomically, so a reader never sees a half-written
/// URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentUrlFile {
    path: PathBuf,
}

// endregion: --- Types

// region:    --- AgentUrlFile

impl AgentUrlFile {
    // --- Constructors ---

    /// Resolve the file this process publishes, from the process environment.
    pub(crate) fn resolve_for_process(agent_name: &str) -> Result<Self> {
        Self::resolve(agent_name, &process_env())
    }

    /// Resolve the file `agent_name` publishes, from an injected environment.
    ///
    /// # Errors
    ///
    /// A name that is not one plain path component is refused: it would
    /// publish outside the agents directory. A cache root that resolves from no
    /// level of the ladder is an error too.
    pub(crate) fn resolve(agent_name: &str, env: &EnvMap) -> Result<Self> {
        let stem = url_file_stem(agent_name)?;
        let root = cache_root(env).map_err(|e| Error::Custom(format!("A2A URL file: {e}")))?;
        let path = root
            .join(PLUGIN_APP_DIR)
            .join(TEAMS_DIR)
            .join(AGENTS_DIR)
            .join(format!("{stem}.{URL_FILE_EXT}"));
        Ok(Self { path })
    }

    // --- Operations ---

    /// Publish `listening_url` to the file.
    ///
    /// The content is the base URL and one trailing newline: a reader that
    /// trims the line it read gets the base back, and a reader that does not
    /// gets an address that still parses.
    pub(crate) fn publish(&self, listening_url: &str) -> Result<()> {
        let Some(parent) = self.path.parent() else {
            return Err(Error::Custom(format!(
                "A2A URL file: no parent directory for {}",
                self.path.display()
            )));
        };
        std::fs::create_dir_all(parent).map_err(|e| {
            Error::Custom(format!("A2A URL file: create {}: {e}", parent.display()))
        })?;

        let temp = self.path.with_extension(format!("{URL_FILE_EXT}.tmp"));
        let content = format!("{listening_url}\n");
        if let Err(e) = std::fs::write(&temp, content) {
            let _ = std::fs::remove_file(&temp);
            return Err(Error::Custom(format!(
                "A2A URL file: write {}: {e}",
                temp.display()
            )));
        }
        std::fs::rename(&temp, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            Error::Custom(format!(
                "A2A URL file: rename onto {}: {e}",
                self.path.display()
            ))
        })
    }
}

// endregion: --- AgentUrlFile

// region:    --- Support

/// The cache root the plugin reads, from the same ladder: the
/// `NU_AGENT_CACHE_HOME` override first, else the XDG cache base (`XDG_CACHE_HOME`,
/// then `HOME/.cache`). An empty value counts as absent at both levels.
fn cache_root(env: &EnvMap) -> core::result::Result<PathBuf, XdgError> {
    match env.get(ENV_CACHE_HOME).filter(|value| !value.is_empty()) {
        Some(raw) => Ok(PathBuf::from(raw)),
        None => xdg::cache_dir_with(env),
    }
}

/// The file name stem for `agent_name`: the card name the spawn flow asks for.
fn url_file_stem(agent_name: &str) -> Result<&str> {
    let plain = !agent_name.is_empty()
        && agent_name != "."
        && agent_name != ".."
        && !agent_name.contains(['/', '\\']);
    if !plain {
        return Err(Error::Custom(format!(
            "A2A URL file: not a publishable agent name: {agent_name:?}"
        )));
    }
    Ok(agent_name)
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/agent_url_file.rs"]
mod agent_url_file_test;

// endregion: --- Tests

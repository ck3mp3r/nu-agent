//! The engine as the declaration source: reading a plugin's `mod.nu` off the
//! blocking pool, and mapping its failure onto the declaration layer's own error.

use std::path::{Path, PathBuf};

use crate::session::blocking::on_pool;

use super::super::declaration::{
    DeclarationError, DeclarationSource, PluginDeclaration, ScriptDeclarations,
};
use super::super::engine::EmbeddedEngine;

// region:    --- DeclarationSource

/// The production declaration source: the embedded engine reads the script.
///
/// The engine is handed the script's own path, and reads it there: the parse keeps
/// the path, so a plugin's `use` of a sibling file resolves in the plugin's
/// directory rather than in the session's cwd.
///
/// The read and the evaluation are nushell's synchronous work, so [`Self::declare`]
/// is synchronous too: the host calls it on the blocking pool, never on a runtime
/// thread. A failure maps onto [`DeclarationError::Script`] — the script could not
/// be read or did not declare itself — so the declaration layer keeps its own
/// error family and the host has one failure to log.
impl DeclarationSource for EmbeddedEngine {
    fn declare(&self, script: &Path) -> Result<ScriptDeclarations, DeclarationError> {
        self.declarations(script)
            .map_err(|error| DeclarationError::Script {
                path: script.display().to_string(),
                message: error.to_string(),
            })
    }
}

/// Read `script`'s declaration on the blocking pool.
pub(super) async fn declare(
    engine: EmbeddedEngine,
    script: PathBuf,
) -> Result<PluginDeclaration, String> {
    on_pool(move || PluginDeclaration::load(&engine, &script))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

// endregion: --- DeclarationSource

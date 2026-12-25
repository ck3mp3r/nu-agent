//! The engine as the declaration source: reading a plugin's script off the
//! blocking pool, and mapping its failure onto the declaration layer's own error.

use std::path::PathBuf;

use crate::session::blocking::on_pool;

use super::super::PluginEngine;
use super::super::declaration::PluginDeclaration;

// region:    --- Functions

/// Read `script`'s declaration on the blocking pool.
///
/// The engine is handed the script's own path, and reads it there: the parse
/// keeps the path, so a plugin's `use` of a sibling file resolves in the
/// plugin's directory rather than in the session's cwd. The read and the
/// evaluation are the engine's synchronous work, so the declaration source's
/// `declare` is synchronous too: the host calls it on the blocking pool, never
/// on a runtime thread.
pub(super) async fn declare(
    engine: PluginEngine,
    script: PathBuf,
) -> Result<PluginDeclaration, String> {
    on_pool(move || PluginDeclaration::load(&engine, &script))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

// endregion: --- Functions

//! Shared fixtures for the engine tests.

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// Every command name the session exposes to a plugin script, as the script
/// itself asks: `scope commands` is the session's own answer, so the surface is
/// read through the engine a plugin runs in, not through a host-side probe.
///
/// The names come back as a list of strings; a name is the command as a script
/// writes it, the flags left off (`http get`).
pub(super) async fn surface(engine: &EmbeddedEngine) -> Result<Vec<String>> {
    let names = engine.eval_script("scope commands | get name").await?;
    names
        .as_list()?
        .iter()
        .map(|name| Ok(name.as_str()?.to_string()))
        .collect()
}

// endregion: --- Test Support

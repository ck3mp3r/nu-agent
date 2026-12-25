//! What a plugin script declares, and where the host reads it from.

use std::path::Path;

use serde_json::Value;

use super::error::DeclarationError;

// region:    --- Constants

/// The command a plugin script defines to declare itself.
#[cfg(feature = "plugin-nu")]
pub(crate) const MANIFEST_COMMAND: &str = "plugin_manifest";

/// The host function a Lua plugin script calls to declare itself, under the Lua
/// backend.
#[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
pub(crate) const MANIFEST_COMMAND: &str = "plugin_manifest";

// endregion: --- Constants

// region:    --- Types

/// What a plugin script declares, as the host reads it from the parsed script:
/// the record `plugin_manifest` returned as engine-neutral JSON, and the names of
/// the commands the script defines.
#[derive(Debug, Clone)]
pub(crate) struct ScriptDeclarations {
    /// The record the script's `plugin_manifest` command returned, as JSON. The
    /// engine converts it once, at extraction, so the declaration readers see no
    /// engine type.
    pub manifest: Value,
    /// Every command the script defines, by name. A declared capability whose
    /// command is absent here is a load failure, not a capability that runs
    /// nothing.
    pub commands: Vec<String>,
}

/// Where the host reads a parsed plugin script's declarations.
///
/// Production evaluates the script on the embedded engine. A host without an
/// engine, and every unit test, substitutes the declarations directly, so the
/// conversion is testable without one.
pub(crate) trait DeclarationSource {
    /// Read `script`'s declarations.
    ///
    /// # Errors
    ///
    /// Returns [`DeclarationError`] when the script cannot be parsed, when it
    /// defines no `plugin_manifest` command, or when that command fails.
    fn declare(&self, script: &Path) -> Result<ScriptDeclarations, DeclarationError>;
}

// endregion: --- Types

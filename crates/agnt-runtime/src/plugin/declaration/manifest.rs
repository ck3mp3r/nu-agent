//! The declaration the host keeps, and the one convert-then-check that builds it.

use std::path::Path;

use agnt_kernel::plugin::PluginManifest;
use nu_protocol::Value;

use super::check::{
    ensure_command_tools, ensure_handlers, ensure_unique_capabilities, ensure_unique_commands,
};
use super::convert::{declared_capabilities, declared_commands, declared_text, declared_tools};
use super::error::DeclarationError;
use super::source::DeclarationSource;

// region:    --- Types

/// A plugin's declaration: its manifest, converted from the record its script
/// returned and checked against the commands the script defines.
#[derive(Debug, Clone)]
pub(crate) struct PluginDeclaration {
    manifest: PluginManifest,
}

// endregion: --- Types

// region:    --- PluginDeclaration: Constructors

impl PluginDeclaration {
    /// Read `script`'s declaration and keep the manifest it declares.
    ///
    /// The source is consulted once: the declaration is converted and checked
    /// here, so nothing downstream re-reads the script.
    ///
    /// # Errors
    ///
    /// Returns [`DeclarationError`] when the source cannot read the script, when
    /// the declared record is not a manifest, or when a declared capability or
    /// tool names a command the script does not define.
    pub fn load(
        source: &(impl DeclarationSource + ?Sized),
        script: &Path,
    ) -> Result<Self, DeclarationError> {
        let declarations = source.declare(script)?;
        let manifest = checked_manifest(&declarations.manifest, &declarations.commands)?;
        Ok(Self { manifest })
    }
}

// endregion: --- PluginDeclaration: Constructors

// region:    --- PluginDeclaration: Accessors

impl PluginDeclaration {
    /// The manifest the host registers: identity, capabilities, tools and slash
    /// commands.
    pub(crate) fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
}

// endregion: --- PluginDeclaration: Accessors

// region:    --- Support

/// The manifest `record` declares, checked against the `commands` the script
/// defines.
fn checked_manifest(
    record: &Value,
    commands: &[String],
) -> Result<PluginManifest, DeclarationError> {
    let record = record
        .as_record()
        .map_err(|_| DeclarationError::NotARecord)?;
    let manifest = PluginManifest {
        name: declared_text(record, "name")?,
        version: declared_text(record, "version")?,
        capabilities: declared_capabilities(record)?,
        tools: declared_tools(record)?,
        commands: declared_commands(record)?,
    };
    ensure_unique_capabilities(&manifest.capabilities)?;
    ensure_unique_commands(&manifest.commands)?;
    ensure_command_tools(&manifest)?;
    ensure_handlers(&manifest, commands)?;
    Ok(manifest)
}

// endregion: --- Support

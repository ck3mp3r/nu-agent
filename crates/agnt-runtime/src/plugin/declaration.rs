//! The plugin script's declarations: the one parse that turns a `.nu` plugin's
//! declared record into the manifest the host registers.
//!
//! A plugin script declares itself by defining `plugin_manifest`, which returns one
//! record: the plugin's name, its version, the capabilities it brings, and the
//! tools it exposes. Each declared capability also names the command the host
//! calls for it, by convention:
//!
//! | Capability | Command |
//! |---|---|
//! | `tool` | one command per declared tool name |
//! | any other capability | the capability's own wire name |
//!
//! The command is the wire name, so nothing spells a second name for it.
//!
//! The boot sequence is: the host reads the script, parses it once, evaluates
//! `plugin_manifest`, lists the commands the script defines, and converts what it
//! got into a [`PluginManifest`]. The engine owns the first four steps and hands
//! them over through [`DeclarationSource`]; this module owns the conversion and the
//! check, and it runs exactly once per script. The engine's own types never leave
//! this file — what the host keeps is `agnt-kernel` data.

use std::path::Path;
use std::str::FromStr;

use agnt_kernel::plugin::{PluginCapability, PluginManifest, PluginTool, UnknownCapability};
use nu_protocol::{Record, Value};

use super::json::json_of;

// region:    --- Constants

/// The command a plugin script defines to declare itself.
pub(crate) const MANIFEST_COMMAND: &str = "plugin_manifest";

// endregion: --- Constants

// region:    --- Types

/// What a plugin script declares, as the host reads it from the parsed script:
/// the record `plugin_manifest` returned, and the names of the commands the script
/// defines.
#[derive(Debug, Clone)]
pub(crate) struct ScriptDeclarations {
    /// The record the script's `plugin_manifest` command returned.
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

/// A plugin's declaration: its manifest, converted from the record its script
/// returned and checked against the commands the script defines.
#[derive(Debug, Clone)]
pub(crate) struct PluginDeclaration {
    manifest: PluginManifest,
}

/// A plugin whose script does not declare a loadable manifest.
#[derive(Debug, thiserror::Error)]
pub(crate) enum DeclarationError {
    /// The script could not be read, parsed or evaluated.
    #[error("the plugin script `{path}` could not be declared: {message}")]
    Script {
        /// The script the host tried to read.
        path: String,
        /// Why the script did not declare itself.
        message: String,
    },
    /// The script's `plugin_manifest` command returned something other than a
    /// record.
    #[error("`plugin_manifest` must return a record")]
    NotARecord,
    /// A declared field is missing, or carries a type the manifest cannot use.
    #[error("the plugin declaration's `{field}` must be a {expected}")]
    Field {
        /// The field that is missing or unusable.
        field: &'static str,
        /// The type the field must carry.
        expected: &'static str,
    },
    /// A declared capability name matches no variant.
    #[error("the plugin declaration's capabilities: {0}")]
    Capability(#[from] UnknownCapability),
    /// The declaration names the same capability more than once.
    #[error("the plugin declaration names the capability `{capability}` twice")]
    DuplicateCapability {
        /// The repeated capability, by its wire name.
        capability: &'static str,
    },
    /// A declared capability names a handler command the script does not define.
    #[error("`{capability}` names the handler `{command}`, which the script does not define")]
    MissingHandler {
        /// The declared capability's wire name.
        capability: &'static str,
        /// The command the capability names.
        command: &'static str,
    },
    /// A declared tool names a command the script does not define.
    #[error("the declared tool `{tool}` is not a command the script defines")]
    MissingTool {
        /// The declared tool's name.
        tool: String,
    },
    /// A declared tool's parameters are not JSON data.
    #[error("the parameters of the declared tool `{tool}` must be JSON data")]
    Parameters {
        /// The declared tool whose parameters are unusable.
        tool: String,
    },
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
    /// The manifest the host registers: identity, capabilities and tools.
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
    };
    ensure_unique_capabilities(&manifest.capabilities)?;
    ensure_handlers(&manifest, commands)?;
    Ok(manifest)
}

/// The text `record` declares at `field`.
fn declared_text(record: &Record, field: &'static str) -> Result<String, DeclarationError> {
    record
        .get(field)
        .and_then(|value| value.as_str().ok())
        .map(str::to_string)
        .ok_or(DeclarationError::Field {
            field,
            expected: "string",
        })
}

/// The capabilities `record` declares.
fn declared_capabilities(record: &Record) -> Result<Vec<PluginCapability>, DeclarationError> {
    declared_list(record, "capabilities")?
        .iter()
        .map(|item| {
            let name = item.as_str().map_err(|_| DeclarationError::Field {
                field: "capabilities",
                expected: "list of capability names",
            })?;
            Ok(PluginCapability::from_str(name)?)
        })
        .collect()
}

/// The tools `record` declares.
fn declared_tools(record: &Record) -> Result<Vec<PluginTool>, DeclarationError> {
    declared_list(record, "tools")?
        .iter()
        .map(declared_tool)
        .collect()
}

/// The tool `entry` declares.
fn declared_tool(entry: &Value) -> Result<PluginTool, DeclarationError> {
    let record = entry.as_record().map_err(|_| DeclarationError::Field {
        field: "tools",
        expected: "list of tool records",
    })?;
    let name = declared_text(record, "name")?;
    let description = declared_text(record, "description")?;
    let parameters = record
        .get("parameters")
        .and_then(json_of)
        .ok_or_else(|| DeclarationError::Parameters { tool: name.clone() })?;
    Ok(PluginTool {
        name,
        description,
        parameters,
    })
}

/// The list `record` declares at `field`.
fn declared_list<'a>(
    record: &'a Record,
    field: &'static str,
) -> Result<&'a [Value], DeclarationError> {
    record
        .get(field)
        .and_then(|value| value.as_list().ok())
        .ok_or(DeclarationError::Field {
            field,
            expected: "list",
        })
}

/// Every declared capability is named once.
///
/// The manifest is faithful data: a repeated capability reaches every seam that
/// iterates the list, so a duplicate `on_prompt` would augment the prompt twice
/// per turn. The parse rejects the repetition here, and nothing downstream
/// collapses it.
fn ensure_unique_capabilities(capabilities: &[PluginCapability]) -> Result<(), DeclarationError> {
    for (index, capability) in capabilities.iter().enumerate() {
        if capabilities[..index].contains(capability) {
            return Err(DeclarationError::DuplicateCapability {
                capability: capability.as_str(),
            });
        }
    }
    Ok(())
}

/// Every declared capability and tool has the command the host calls for it.
fn ensure_handlers(manifest: &PluginManifest, commands: &[String]) -> Result<(), DeclarationError> {
    for capability in &manifest.capabilities {
        let Some(command) = handler_command(*capability) else {
            continue;
        };
        if !commands.iter().any(|defined| defined == command) {
            return Err(DeclarationError::MissingHandler {
                capability: capability.as_str(),
                command,
            });
        }
    }
    for tool in &manifest.tools {
        if !commands.iter().any(|defined| defined == &tool.name) {
            return Err(DeclarationError::MissingTool {
                tool: tool.name.clone(),
            });
        }
    }
    Ok(())
}

/// The command the host calls for `capability`, when it calls one.
///
/// A `tool` capability names no single command, because every declared tool name is
/// one. Every other capability's handler is the capability's own wire name, so the
/// host spells no second name and a declaration is checked against the same text
/// the manifest carries.
fn handler_command(capability: PluginCapability) -> Option<&'static str> {
    match capability {
        PluginCapability::Tool => None,
        _ => Some(capability.as_str()),
    }
}

// endregion: --- Support

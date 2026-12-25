//! The plugin script's declarations: the one parse that turns a `.nu` plugin's
//! declared record into the manifest the host registers.
//!
//! A plugin script declares itself by defining `plugin_manifest`, which returns one
//! record: the plugin's name, its version, the capabilities it brings, the tools it
//! exposes, and the slash commands it declares. Each declared capability also names
//! the command the host calls for it, by convention:
//!
//! | Capability | Command |
//! |---|---|
//! | every capability | the capability's own wire name |
//!
//! The command is the wire name, so nothing spells a second name for it. A tool
//! declares no capability: its own name is the command the host calls, and the
//! optional `preview` it may declare is the second command the host calls before
//! the gate.
//!
//! The boot sequence is: the host reads the script, parses it once, evaluates
//! `plugin_manifest`, lists the commands the script defines, and converts what it
//! got into a [`PluginManifest`](agnt_kernel::plugin::PluginManifest). The engine
//! owns the first four steps and hands them over through `DeclarationSource` as
//! JSON; this module owns the conversion and the check, and it runs exactly once
//! per script. The engine's own types never leave this module — what the host
//! keeps is `agnt-kernel` data.

// region:    --- Modules

mod check;
mod convert;
mod error;
mod manifest;
mod source;

pub(crate) use error::DeclarationError;
pub(crate) use manifest::PluginDeclaration;
#[cfg(feature = "plugin-nu")]
pub(crate) use source::MANIFEST_COMMAND;
#[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
pub(crate) use source::MANIFEST_COMMAND;
pub(crate) use source::{DeclarationSource, ScriptDeclarations};

// endregion: --- Modules

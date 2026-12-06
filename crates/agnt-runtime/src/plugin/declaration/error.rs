//! Why a plugin's declaration did not load.

use agnt_kernel::plugin::UnknownCapability;

// region:    --- Types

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
    /// A declared tool names a preview command the script does not define.
    #[error(
        "the declared tool `{tool}` names the preview `{command}`, which the script does not define"
    )]
    MissingPreview {
        /// The declared tool's name.
        tool: String,
        /// The preview command the tool names.
        command: String,
    },
    /// A declared tool's parameters are not JSON data.
    #[error("the parameters of the declared tool `{tool}` must be JSON data")]
    Parameters {
        /// The declared tool whose parameters are unusable.
        tool: String,
    },
    /// The declaration names the same command more than once.
    #[error("the plugin declaration names the command `{name}` twice")]
    DuplicateCommand {
        /// The repeated command, by its name.
        name: String,
    },
    /// A declared command's name is empty, carries whitespace, or carries the `/`
    /// the surface renders.
    #[error(
        "the command name `{name}` must be non-empty, carry no whitespace, and start without `/`"
    )]
    InvalidCommandName {
        /// The name the declaration carries.
        name: String,
    },
    /// A declared command names a tool the manifest does not declare.
    #[error("the command `{command}` names the tool `{tool}`, which the plugin does not declare")]
    UnknownCommandTool {
        /// The declared command whose tool list is unusable.
        command: String,
        /// The tool name the command lists.
        tool: String,
    },
}

// endregion: --- Types

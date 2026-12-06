//! The checks the parse owes a declared manifest: each declared part is named
//! once, and each names a command the script defines.

use agnt_kernel::plugin::{PluginCapability, PluginCommand, PluginManifest};

use super::error::DeclarationError;

// region:    --- Support

/// Every declared capability is named once.
///
/// The manifest is faithful data: a repeated capability reaches every seam that
/// iterates the list, so a duplicate `on_prompt` would augment the prompt twice
/// per turn. The parse rejects the repetition here, and nothing downstream
/// collapses it.
pub(super) fn ensure_unique_capabilities(
    capabilities: &[PluginCapability],
) -> Result<(), DeclarationError> {
    for (index, capability) in capabilities.iter().enumerate() {
        if capabilities[..index].contains(capability) {
            return Err(DeclarationError::DuplicateCapability {
                capability: capability.as_str(),
            });
        }
    }
    Ok(())
}

/// Every declared command is named once.
///
/// A repeated name is rejected here for the reason a repeated capability is: the
/// manifest is faithful data, so the registry would receive one command twice.
pub(super) fn ensure_unique_commands(commands: &[PluginCommand]) -> Result<(), DeclarationError> {
    for (index, command) in commands.iter().enumerate() {
        if commands[..index]
            .iter()
            .any(|seen| seen.name == command.name)
        {
            return Err(DeclarationError::DuplicateCommand {
                name: command.name.clone(),
            });
        }
    }
    Ok(())
}

/// A command's name is the `/` label without its `/`.
///
/// The surface renders the slash, so a name that is empty or already carries one
/// would render a label the user cannot type.
///
/// The resolver keys the first whitespace-delimited token after the `/`, so a name
/// that carries whitespace is one no invocation can reach: the registry would hold
/// a command the user can never run.
pub(super) fn ensure_command_name(name: &str) -> Result<(), DeclarationError> {
    if name.is_empty() || name.starts_with('/') || name.contains(char::is_whitespace) {
        return Err(DeclarationError::InvalidCommandName {
            name: name.to_string(),
        });
    }
    Ok(())
}

/// Every tool a declared command names is a tool the plugin declares.
///
/// The tool list is display and validation data: naming a tool the plugin does not
/// expose would list a capability the plugin does not have.
pub(super) fn ensure_command_tools(manifest: &PluginManifest) -> Result<(), DeclarationError> {
    for command in &manifest.commands {
        for tool in &command.tools {
            if !manifest.tools.iter().any(|declared| &declared.name == tool) {
                return Err(DeclarationError::UnknownCommandTool {
                    command: command.name.clone(),
                    tool: tool.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Every declared capability and tool has the command the host calls for it, and
/// every declared preview names one too.
///
/// A capability's handler is the capability's own wire name, so the host spells
/// no second name and a declaration is checked against the same text the manifest
/// carries. A tool's handler is the tool's own name, and its preview is the command
/// the tool names: the host calls that command before the gate, so a preview the
/// script does not define would be a card that never draws.
pub(super) fn ensure_handlers(
    manifest: &PluginManifest,
    commands: &[String],
) -> Result<(), DeclarationError> {
    for capability in &manifest.capabilities {
        let command = capability.as_str();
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
        if let Some(preview) = &tool.preview
            && !commands.iter().any(|defined| defined == preview)
        {
            return Err(DeclarationError::MissingPreview {
                tool: tool.name.clone(),
                command: preview.clone(),
            });
        }
    }
    Ok(())
}

// endregion: --- Support

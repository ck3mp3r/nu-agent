//! What a Lua plugin script declares: the table it hands `plugin_manifest` and
//! the commands it defines.

// region:    --- Modules

use std::path::Path;

use super::LuaEngine;
use super::bridges::InterruptCell;
use super::script::ScriptState;
use crate::plugin::declaration::{DeclarationError, DeclarationSource, ScriptDeclarations};

// endregion: --- Modules

// region:    --- DeclarationSource

/// Read `script`'s declarations: the table its `plugin_manifest` call handed
/// over, as JSON, and the name of every global the script binds to a function.
///
/// A plugin script declares itself by calling the host function
/// [`MANIFEST_COMMAND`](crate::plugin::declaration::MANIFEST_COMMAND) with its
/// manifest table, the Lua mirror of the Nushell `plugin_manifest` command. The
/// state built for this read is the one the engine keeps resident: the script
/// runs once, declares its manifest and binds its commands, and every later
/// evaluation calls the functions that state holds.
///
/// Lua draws no line between the list and the record, so any empty table encodes
/// as an empty list: `capabilities = {}` and `tools = {}` are the manifest's own
/// empty cases, and a nested empty table such as `properties = {}` encodes as an
/// empty list too.
///
/// A failure is [`DeclarationError::Script`] naming the script: the script
/// either declared itself or it did not.
impl DeclarationSource for LuaEngine {
    fn declare(&self, script: &Path) -> core::result::Result<ScriptDeclarations, DeclarationError> {
        let source = std::fs::read_to_string(script)
            .map_err(|error| failure(script, format!("the script could not be read: {error}")))?;
        let interrupt = InterruptCell::new();
        let mut host = self.bridge(interrupt.clone());
        host.plugin_dir = script
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(Path::to_path_buf);
        let state = ScriptState::build(&host, &source, &script.display().to_string())
            .map_err(|message| failure(script, message))?;
        let commands = state.commands();
        let manifest = state.declared().ok_or_else(|| {
            failure(
                script,
                "the plugin defines no `plugin_manifest` declaration",
            )
        })?;
        self.record_state(state, interrupt);
        Ok(ScriptDeclarations { manifest, commands })
    }
}

// endregion: --- DeclarationSource

// region:    --- Support

/// The declaration failure naming `script` for `message`.
fn failure(script: &Path, message: impl Into<String>) -> DeclarationError {
    DeclarationError::Script {
        path: script.display().to_string(),
        message: message.into(),
    }
}

// endregion: --- Support

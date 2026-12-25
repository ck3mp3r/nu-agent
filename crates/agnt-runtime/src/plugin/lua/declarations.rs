//! What a Lua plugin script declares: the table it hands `plugin_manifest` and
//! the commands it defines.

// region:    --- Modules

use std::path::Path;

use super::LuaEngine;
use super::script::ScriptState;
use crate::plugin::declaration::{DeclarationError, DeclarationSource, ScriptDeclarations};
use crate::plugin::engine::EvalClass;

// endregion: --- Modules

// region:    --- DeclarationSource

/// Read `script`'s declarations: the table its `plugin_manifest` call handed
/// over, as JSON, and the name of every global the script binds to a function.
///
/// A plugin script declares itself by calling the host function
/// [`MANIFEST_COMMAND`](crate::plugin::declaration::MANIFEST_COMMAND) with its
/// manifest table, the Lua mirror of the Nushell `plugin_manifest` command. The
/// state is built for this one read and dropped at its end: the script runs once,
/// declares its manifest, and nothing of it outlives the declaration.
///
/// The engine remembers the script it declared, because the state does not
/// outlive the read: every evaluation runs the script again on a state of its
/// own.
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
        let state = ScriptState::new(&self.bridge(EvalClass::Lifecycle))
            .map_err(|message| failure(script, message))?;
        state
            .run(&source, &script.display().to_string())
            .map_err(|message| failure(script, message))?;
        let commands = state.commands();
        let manifest = state.declared().ok_or_else(|| {
            failure(
                script,
                "the plugin defines no `plugin_manifest` declaration",
            )
        })?;
        self.record_script(script);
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

//! One script's Lua state: built for one call, run once, and dropped at its end.

// region:    --- Modules

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use mlua::{Function, Lua, Table, Value, Variadic};
use serde_json::Value as JsonValue;

use crate::plugin::declaration::MANIFEST_COMMAND;

use super::bridges::{self, BridgeHost};

// endregion: --- Modules

// region:    --- Types

/// One script's Lua state: the host bridges registered in it, and the manifest
/// the script declared through `plugin_manifest`.
///
/// A Lua state is `!Sync`, so one is built per read or per evaluation and
/// dropped at its end: nothing of it outlives the call. Every call runs the
/// script again, which is what makes a call's answers depend on nothing but the
/// script and the host services its state was handed.
pub(super) struct ScriptState {
    lua: Lua,
    manifest: Rc<RefCell<Option<JsonValue>>>,
    /// The function globals the state held before the script ran: the standard
    /// library's, and the host function a script declares its manifest with.
    baseline: BTreeSet<String>,
}

// endregion: --- Types

// region:    --- ScriptState

impl ScriptState {
    /// A state with `host`'s bridges registered and no script run yet.
    ///
    /// # Errors
    ///
    /// Returns the Lua runtime's failure text when the state cannot be built.
    pub(super) fn new(host: &BridgeHost) -> core::result::Result<Self, String> {
        let lua = Lua::new();
        forbid_exit(&lua).map_err(|error| error.to_string())?;
        bridges::register(&lua, host).map_err(|error| error.to_string())?;
        // The host's bridges are the host's own surface, so what counts as the
        // script's is taken after them. `plugin_manifest` is registered after
        // this point on purpose: it is the Lua stand-in for the
        // `def plugin_manifest` every Nushell plugin script declares, and the
        // declaration face reads it as the script's.
        let baseline = functions_of(&lua);
        let manifest: Rc<RefCell<Option<JsonValue>>> = Rc::new(RefCell::new(None));
        register_manifest(&lua, Rc::clone(&manifest)).map_err(|error| error.to_string())?;
        Ok(Self {
            lua,
            manifest,
            baseline,
        })
    }

    /// Run `source`, named `name`, into the state.
    ///
    /// The name is the script's own path when it has one: the runtime names a
    /// failure of the script by it.
    pub(super) fn run(&self, source: &str, name: &str) -> core::result::Result<(), String> {
        self.lua
            .load(source)
            .set_name(name)
            .exec()
            .map_err(|error| error.to_string())
    }

    /// The manifest table the script handed `plugin_manifest`, as JSON.
    pub(super) fn declared(&self) -> Option<JsonValue> {
        self.manifest.borrow_mut().take()
    }

    /// The global function `name` the script defines, when it defines one.
    pub(super) fn function(&self, name: &str) -> Option<Function> {
        match self.lua.globals().get::<Value>(name) {
            Ok(Value::Function(function)) => Some(function),
            _ => None,
        }
    }

    /// The name of every global the script bound to a function, in name order.
    ///
    /// What the state held before the script ran is not the script's: the
    /// standard library is the runtime's, and `plugin_manifest` is the host's.
    pub(super) fn commands(&self) -> Vec<String> {
        functions_of(&self.lua)
            .difference(&self.baseline)
            .cloned()
            .collect()
    }

    /// The state the script's answers are read from.
    pub(super) fn lua(&self) -> &Lua {
        &self.lua
    }
}

// endregion: --- ScriptState

// region:    --- Support

/// Take the process-terminating surface out of `lua`.
///
/// A Lua state's `os` library carries `os.exit`, and a plugin that called it
/// would end the agent process — from its declaration as much as from any
/// evaluation. The host's own surface registers no `exit`, so that one field is
/// replaced by a host function that raises: the call fails with the host's own
/// sentence instead of taking the session with it. The rest of `os` stays, so a
/// plugin still reads the clock and the environment.
fn forbid_exit(lua: &Lua) -> mlua::Result<()> {
    let os: Table = lua.globals().get("os")?;
    let refuse = lua.create_function(|_, _: Variadic<Value>| -> mlua::Result<()> {
        Err(mlua::Error::RuntimeError(
            "the plugin may not exit the host".to_string(),
        ))
    })?;
    os.set("exit", refuse)
}

/// Every global `lua` binds to a function, by name.
fn functions_of(lua: &Lua) -> BTreeSet<String> {
    lua.globals()
        .pairs::<Value, Value>()
        .filter_map(core::result::Result::ok)
        .filter_map(|(key, value)| match (key, value) {
            (Value::String(name), Value::Function(_)) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect()
}

/// Register the host function a script declares its manifest with.
///
/// The table the script passes is captured as JSON: the declaration layer and
/// the manifest the host keeps carry JSON, so no Lua value outlives the read.
fn register_manifest(lua: &Lua, manifest: Rc<RefCell<Option<JsonValue>>>) -> mlua::Result<()> {
    let register = lua.create_function(move |_, value: Value| {
        let json = serde_json::to_value(
            value
                .to_serializable()
                .deny_recursive_tables(false)
                .encode_empty_tables_as_array(true),
        )
        .map_err(|error| {
            mlua::Error::RuntimeError(format!(
                "the declared manifest table has no JSON form: {error}"
            ))
        })?;
        *manifest.borrow_mut() = Some(json);
        Ok(())
    })?;
    lua.globals().set(MANIFEST_COMMAND, register)
}

// endregion: --- Support

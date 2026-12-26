//! One script's Lua state: built once at declaration, and held resident by the
//! engine for every call after it.

// region:    --- Modules

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use mlua::{Function, Lua, Table, Value, Variadic};
use serde_json::Value as JsonValue;

use crate::plugin::declaration::MANIFEST_COMMAND;

use super::bridges::{self, BridgeHost};

// endregion: --- Modules

// region:    --- Types

/// One script's Lua state: the host bridges registered in it, the manifest the
/// script declared through `plugin_manifest`, and the commands it defines.
///
/// The state is built once, at declaration: the script's top level runs into it
/// then, and every later call only looks up the function it names. With `send`
/// on, the state is `Send + Sync`, so the engine holds it behind one lock and
/// serializes concurrent calls on it.
pub(super) struct ScriptState {
    lua: Lua,
    manifest: Arc<Mutex<Option<JsonValue>>>,
    /// The global functions the script bound, in name order.
    commands: Vec<String>,
}

// endregion: --- Types

// region:    --- ScriptState

impl ScriptState {
    /// A state with `host`'s bridges registered and `source` run into it, named
    /// `name`.
    ///
    /// The name is the script's own path when it has one: the runtime names a
    /// failure of the script by it.
    ///
    /// # Errors
    ///
    /// Returns the Lua runtime's failure text when the state cannot be built or
    /// the script does not run.
    pub(super) fn build(
        host: &BridgeHost,
        source: &str,
        name: &str,
    ) -> core::result::Result<Self, String> {
        let lua = Lua::new();
        forbid_host_surface(&lua).map_err(|error| error.to_string())?;
        if let Some(dir) = &host.plugin_dir {
            extend_package_path(&lua, dir).map_err(|error| error.to_string())?;
        }
        bridges::register(&lua, host).map_err(|error| error.to_string())?;
        // The host's bridges are the host's own surface, so what counts as the
        // script's is taken after them. `plugin_manifest` is registered after
        // this point on purpose: it is the Lua stand-in for the
        // `def plugin_manifest` every Nushell plugin script declares, and the
        // declaration face reads it as the script's.
        let baseline = functions_of(&lua);
        let manifest: Arc<Mutex<Option<JsonValue>>> = Arc::new(Mutex::new(None));
        register_manifest(&lua, Arc::clone(&manifest)).map_err(|error| error.to_string())?;
        lua.load(source)
            .set_name(name)
            .exec()
            .map_err(|error| error.to_string())?;
        let commands = functions_of(&lua).difference(&baseline).cloned().collect();
        Ok(Self {
            lua,
            manifest,
            commands,
        })
    }

    /// The manifest table the script handed `plugin_manifest`, as JSON.
    pub(super) fn declared(&self) -> Option<JsonValue> {
        lock(&self.manifest).take()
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
        self.commands.clone()
    }

    /// The state the script's answers are read from.
    pub(super) fn lua(&self) -> &Lua {
        &self.lua
    }
}

// endregion: --- ScriptState

// region:    --- Support

/// The `io` table's faces: the library's own functions and the three standard
/// file handles it carries. Each is replaced by a refusal, so no face of `io`
/// opens, reads or writes a file.
const IO_FACES: [&str; 14] = [
    "close", "flush", "input", "lines", "open", "output", "popen", "read", "tmpfile", "type",
    "write", "stdin", "stdout", "stderr",
];

/// The base-library loaders that read a file by path.
const FILE_LOADERS: [&str; 2] = ["dofile", "loadfile"];

/// The `os` calls that reach a process, a file, the environment, the working
/// directory or the locale. The clock (`os.time`, `os.clock`, `os.date`,
/// `os.difftime`) stays. `chdir` is not in Lua 5.4's `os`, and is refused under
/// the same rule so no version of the library leaves it open.
const OS_REFUSED: [&str; 7] = [
    "chdir",
    "execute",
    "getenv",
    "remove",
    "rename",
    "setlocale",
    "tmpname",
];

/// Take the host-reaching surface out of `lua`'s standard library, before the
/// plugin runs.
///
/// A `Lua::new()` state carries the safe Lua standard library, and part of it
/// reaches the host process: `io` opens and writes files, `dofile` and
/// `loadfile` read a file by path, and `os` runs commands, touches files, reads
/// the environment and changes the working directory or locale. A plugin
/// reaches the host only through the host's own bridges, so every one of those
/// faces is replaced by a host function that raises the host's refusal instead
/// of running.
///
/// What stays is what a plugin computes with: `math`, `string`, `table`,
/// `utf8`, `coroutine`, the clock, and the module loader `require`/`package`
/// (whose C-module searchers mlua already defuses).
fn forbid_host_surface(lua: &Lua) -> mlua::Result<()> {
    forbid_exit(lua)?;
    let io: Table = lua.globals().get("io")?;
    for name in IO_FACES {
        io.set(name, refusal(lua, &format!("io.{name}"))?)?;
    }
    for name in FILE_LOADERS {
        lua.globals().set(name, refusal(lua, name)?)?;
    }
    let os: Table = lua.globals().get("os")?;
    for name in OS_REFUSED {
        os.set(name, refusal(lua, &format!("os.{name}"))?)?;
    }
    Ok(())
}

/// Take the process-terminating surface out of `lua`.
///
/// A Lua state's `os` library carries `os.exit`, and a plugin that called it
/// would end the agent process — from its declaration as much as from any
/// evaluation. The host's own surface registers no `exit`, so that one field is
/// replaced by a host function that raises: the call fails with the host's own
/// sentence instead of taking the session with it.
fn forbid_exit(lua: &Lua) -> mlua::Result<()> {
    let os: Table = lua.globals().get("os")?;
    let refuse = lua.create_function(|_, _: Variadic<Value>| -> mlua::Result<()> {
        Err(mlua::Error::RuntimeError(
            "the plugin may not exit the host".to_string(),
        ))
    })?;
    os.set("exit", refuse)
}

/// A host function that raises the host's refusal of the call `name`.
fn refusal(lua: &Lua, name: &str) -> mlua::Result<Function> {
    let sentence = format!("the plugin may not call `{name}`");
    lua.create_function(move |_, _: Variadic<Value>| -> mlua::Result<()> {
        Err(mlua::Error::RuntimeError(sentence.clone()))
    })
}

/// Prepend `dir`'s two module templates to the state's `package.path`, so a
/// `require` finds a sibling file module or a directory package beside the
/// plugin's entry script.
///
/// The plugin's own templates — `<dir>/?.lua` and `<dir>/?/init.lua`, in that
/// order, the stock Lua path shape — go ahead of the inherited default, and the
/// default stays behind them: a module the plugin ships wins over a system
/// module of the same name, and every module the default already found is
/// still found.
fn extend_package_path(lua: &Lua, dir: &Path) -> mlua::Result<()> {
    let package: Table = lua.globals().get("package")?;
    let default: String = package.get("path")?;
    let file = dir.join("?.lua");
    let package_entry = dir.join("?").join("init.lua");
    package.set(
        "path",
        format!("{};{};{default}", file.display(), package_entry.display()),
    )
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
fn register_manifest(lua: &Lua, manifest: Arc<Mutex<Option<JsonValue>>>) -> mlua::Result<()> {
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
        *lock(&manifest) = Some(json);
        Ok(())
    })?;
    lua.globals().set(MANIFEST_COMMAND, register)
}

/// Lock `cell`, recovering the value when a previous holder panicked.
fn lock<T>(cell: &Mutex<T>) -> MutexGuard<'_, T> {
    cell.lock().unwrap_or_else(|poison| poison.into_inner())
}

// endregion: --- Support

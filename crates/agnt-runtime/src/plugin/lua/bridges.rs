//! The host's Lua bridges: the tables a script calls to reach host state it does
//! not own.
//!
//! Four globals, one per service: `log` (the host's log sink), `ui` (the viewport
//! width and the resolved palette the surface last published), `config` (the
//! readable settings) and `exec` (one command line in a managed child). Every one
//! answers from the host services its state was built with, and none of them can
//! write: the configuration is read-only and the log sink is the only thing a
//! script reaches that the host owns.
//!
//! The services are the Nushell bridges' own
//! ([`crate::plugin::host`]): the settings come from the one
//! [`ReadableSettings`](crate::plugin::host::ReadableSettings) builder, the level
//! split is the host's [`parse_level`], and the managed call is
//! [`crate::plugin::exec_core`]'s — so both backends answer one behaviour.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use mlua::{Function, Lua, LuaSerdeExt, Table};

use crate::plugin::exec_core::{self, DEFAULT_EXEC_TIMEOUT, ManagedCall};
use crate::plugin::host::{HostServices, LogSink, parse_level};

// endregion: --- Modules

// region:    --- Constants

/// The log levels a script writes a line at: one function per level on the
/// `log` table.
const LOG_LEVELS: [&str; 3] = ["info", "warn", "error"];

// endregion: --- Constants

// region:    --- Types

/// What one script's bridges answer from: the host's services, the sink its log
/// lines land in, the directory a managed call starts in, and the flag that
/// interrupts a cancelled call.
#[derive(Clone)]
pub(super) struct BridgeHost {
    pub(super) services: HostServices,
    pub(super) sink: Arc<dyn LogSink>,
    pub(super) cwd: PathBuf,
    pub(super) interrupt: Arc<AtomicBool>,
}

// endregion: --- Types

// region:    --- Functions

/// Register the host's bridges in `lua`: the `log`, `ui`, `config` and `exec`
/// globals.
pub(super) fn register(lua: &Lua, host: &BridgeHost) -> mlua::Result<()> {
    let globals = lua.globals();
    globals.set("log", log_table(lua, host)?)?;
    globals.set("ui", ui_table(lua, host)?)?;
    globals.set("config", config_table(lua, host)?)?;
    globals.set("exec", exec_function(lua, host)?)?;
    Ok(())
}

// endregion: --- Functions

// region:    --- Support

/// The `log` bridge: `log.info`, `log.warn` and `log.error`, one line each into
/// the host's sink.
fn log_table(lua: &Lua, host: &BridgeHost) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    for name in LOG_LEVELS {
        let level = parse_level(name)
            .ok_or_else(|| mlua::Error::RuntimeError(format!("`{name}` is not a log level")))?;
        let sink = Arc::clone(&host.sink);
        let emit = lua.create_function(move |_, message: String| {
            sink.record_log(level, &message);
            Ok(())
        })?;
        table.set(name, emit)?;
    }
    Ok(table)
}

/// The `ui` bridge: the viewport width and the resolved palette the surface last
/// published, read at each call, so a plugin renders for the terminal the
/// session is drawing into right now.
fn ui_table(lua: &Lua, host: &BridgeHost) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    let display = host.services.display().clone();
    let width = {
        let display = display.clone();
        lua.create_function(move |_, ()| Ok(i64::from(display.width())))?
    };
    let palette = lua.create_function(move |lua, ()| lua.to_value(&display.palette()))?;
    table.set("width", width)?;
    table.set("palette", palette)?;
    Ok(table)
}

/// The `config` bridge: `config.get([field])` answers the readable settings.
///
/// The nine keys are the ones the Nushell `agent-config` Decl answers, built by
/// the one builder both bridges feed. A field read answers that setting alone
/// under its own name; an unknown field raises the refusal that lists the
/// readable keys.
fn config_table(lua: &Lua, host: &BridgeHost) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    let services = host.services.clone();
    let get = lua.create_function(move |lua, field: Option<String>| {
        let settings = services.readable_settings();
        let entries = settings
            .read(field.as_deref())
            .map_err(mlua::Error::RuntimeError)?;
        let answer = lua.create_table()?;
        for (key, value) in entries {
            answer.set(key, lua.to_value(&value)?)?;
        }
        Ok(answer)
    })?;
    table.set("get", get)?;
    Ok(table)
}

/// The `exec` bridge: one command line in a managed child, answered as
/// `{ stdout, stderr, exit_code }`.
///
/// The call runs under the host's default deadline and the interrupt flag the
/// evaluation was handed, so a cancelled turn kills the child's whole process
/// group exactly as it does for a Nushell plugin.
fn exec_function(lua: &Lua, host: &BridgeHost) -> mlua::Result<Function> {
    let cwd = host.cwd.clone();
    let interrupt = Arc::clone(&host.interrupt);
    lua.create_function(move |lua, (command, args): (String, Option<Vec<String>>)| {
        let call = ManagedCall {
            command_line: command_line(&command, args.as_deref().unwrap_or_default())?,
            cwd: cwd.clone(),
            timeout: DEFAULT_EXEC_TIMEOUT,
        };
        let output = exec_core::run_managed(&call, &interrupt)
            .map_err(|error| mlua::Error::RuntimeError(error.to_string()))?;
        let result = lua.create_table()?;
        result.set("exit_code", output.exit_code)?;
        result.set("stdout", output.stdout)?;
        result.set("stderr", output.stderr)?;
        Ok(result)
    })
}

/// `command` with `args`, as one command line for the platform shell.
///
/// A call with no argument runs `command` as written, so a script that has a
/// whole command line passes it as one; a call with arguments quotes each word
/// and joins them, so no argument reaches the shell as more than one word.
fn command_line(command: &str, args: &[String]) -> mlua::Result<String> {
    if args.is_empty() {
        return Ok(command.to_string());
    }
    shlex::try_join(std::iter::once(command).chain(args.iter().map(String::as_str))).map_err(
        |error| mlua::Error::RuntimeError(format!("the command line has no shell form: {error}")),
    )
}

// endregion: --- Support

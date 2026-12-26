//! The Lua backend's engine: its declaration face and its eval faces.
//!
//! The declaration builds one Lua state, runs the plugin's script into it once
//! and holds the state resident. Every later evaluation calls the command the
//! script defines on that one state, so the script's top level runs once per
//! engine and the plugin keeps the globals its top level bound. What the engine
//! holds beside the state is what the calls share: the session's cwd, the host's
//! services, the turn's interrupt gate and the log sink the script's lines land
//! in.
//!
//! Evaluation is synchronous, because calling into a Lua state is. Every
//! asynchronous face hands the work to the blocking pool
//! ([`on_pool`](crate::session::blocking::on_pool)), so no runtime thread ever
//! parks inside a plugin script.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use mlua::{LuaSerdeExt, Value, Variadic};
use serde_json::Value as JsonValue;

use crate::error::RuntimeError;
use crate::plugin::engine::{EngineError, EvalClass, ToolGate};
use crate::plugin::host::{HostLog, HostServices, LogSink};
use crate::session::blocking::on_pool;
use crate::tools::closure::ClosureEvaluator;

use super::bridges::{BridgeHost, InterruptCell};
use super::script::ScriptState;

// endregion: --- Modules

// region:    --- Types

/// The Lua backend's engine.
///
/// The engine declares a plugin script by building one Lua state and running
/// the script into it once
/// ([`crate::plugin::declaration::DeclarationSource`]), and evaluates the
/// commands it defines on that resident state. Cheap to clone: every clone
/// reaches the same declared state, host services and interrupt gate, which is
/// what the seams that hold an engine need. Crate-only: a session reaches its
/// engine through [`crate::plugin::default_engine`], so the neutral layer never
/// names this type.
#[derive(Clone)]
pub(crate) struct LuaEngine {
    inner: Arc<Inner>,
}

/// What every evaluation on one engine shares.
struct Inner {
    /// The directory a managed shell-out starts in.
    cwd: PathBuf,
    /// The services the host bridges answer from.
    host: HostServices,
    /// The turn's interrupt gate, when the host runs this session: a tool
    /// evaluation takes it, and its flag is the one an `exec` reads.
    gate: Option<ToolGate>,
    /// Where the lines a script logs land.
    sink: Arc<dyn LogSink>,
    /// The script the engine evaluates, once its declaration built its state.
    script: DeclaredScript,
}

/// The script one engine evaluates, held resident from its declaration.
#[derive(Default)]
struct DeclaredScript {
    resident: Mutex<Option<Resident>>,
}

/// One declared script's resident state and the cell its bridges read the
/// call's interrupt flag from.
struct Resident {
    state: ScriptState,
    interrupt: InterruptCell,
}

// endregion: --- Types

// region:    --- DeclaredScript

impl DeclaredScript {
    /// Hold `state`, built by the declaration, as the script this engine
    /// evaluates.
    fn record(&self, state: ScriptState, interrupt: InterruptCell) {
        *lock(&self.resident) = Some(Resident { state, interrupt });
    }

    /// The lock around the resident state, held for the length of one call.
    fn guard(&self) -> MutexGuard<'_, Option<Resident>> {
        lock(&self.resident)
    }
}

// endregion: --- DeclaredScript

// region:    --- LuaEngine: Constructors

impl LuaEngine {
    /// An engine over `cwd`, reading `host`, whose log lines land in the host's
    /// own log crate.
    pub(crate) fn new(
        cwd: impl Into<PathBuf>,
        host: HostServices,
    ) -> core::result::Result<Self, EngineError> {
        Self::with_log_sink(cwd, host, HostLog, None)
    }

    /// An engine whose tool evaluations are gated by `gate`, whose log lines
    /// land in the host's own log crate.
    pub(crate) fn new_gated(
        cwd: impl Into<PathBuf>,
        host: HostServices,
        gate: ToolGate,
    ) -> core::result::Result<Self, EngineError> {
        Self::with_log_sink(cwd, host, HostLog, Some(gate))
    }

    /// An engine whose `log` bridge hands each line to `sink`.
    ///
    /// This is the seam `new` takes with the production sink. A test passes its
    /// own sink and asserts on what the script's `log.info` recorded, so no test
    /// depends on the one-logger-per-process `log` registry or on test ordering.
    pub(crate) fn with_log_sink<S: LogSink>(
        cwd: impl Into<PathBuf>,
        host: HostServices,
        sink: S,
        gate: Option<ToolGate>,
    ) -> core::result::Result<Self, EngineError> {
        Ok(Self {
            inner: Arc::new(Inner {
                cwd: cwd.into(),
                host,
                gate,
                sink: Arc::new(sink),
                script: DeclaredScript::default(),
            }),
        })
    }
}

// endregion: --- LuaEngine: Constructors

// region:    --- LuaEngine: Evaluation

impl LuaEngine {
    /// Call the plugin's own command `command` with `arguments`, and answer what
    /// it produced.
    ///
    /// This is the tool seam: the model's JSON arguments bind to the Lua
    /// function's parameters, and the function's answer becomes JSON again. Lua
    /// gives the host no parameter signature to read, so the named arguments bind
    /// positionally in the alphabetical order of their names — one value per
    /// parameter.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::MissingCommand`] when the script defines no such
    /// command or no script was declared, [`EngineError::Arguments`] when the
    /// arguments are not an object or the answer has no JSON form, and
    /// [`EngineError::Lua`] when the script does not evaluate.
    ///
    /// `class` decides what may interrupt the call: a tool call reads the turn's
    /// interrupt flag, so a cancelled turn still kills the process group its call
    /// started; a handler reads a flag nothing sets, so a turn cancel never takes
    /// a beat of its own with it.
    pub(crate) async fn eval_command(
        &self,
        command: &str,
        arguments: JsonValue,
        class: EvalClass,
    ) -> core::result::Result<JsonValue, EngineError> {
        let engine = self.clone();
        let command = command.to_string();
        on_pool(move || engine.evaluate(&command, &arguments, class)).await?
    }

    /// Call a lifecycle handler and answer what it produced, bounded by
    /// `timeout` of wall-clock time.
    ///
    /// The timeout bounds the caller alone: a call that expired keeps holding
    /// the resident state's lock until its Lua call finishes, so later
    /// evaluations on the engine wait behind it.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Deadline`] when the handler is still running at
    /// `timeout`, and any [`EngineError`] the call itself answers.
    pub(crate) async fn eval_handler(
        &self,
        command: &str,
        arguments: JsonValue,
        timeout: Duration,
    ) -> core::result::Result<JsonValue, EngineError> {
        match tokio::time::timeout(
            timeout,
            self.eval_command(command, arguments, EvalClass::Lifecycle),
        )
        .await
        {
            Ok(answer) => answer,
            Err(_elapsed) => Err(EngineError::Deadline(timeout)),
        }
    }

    /// Call the script's command `command` with `arguments`, synchronously.
    ///
    /// The call takes the resident state's lock before it enters the turn's
    /// gate and holds it until the gate is released, so two overlapping
    /// evaluations on one engine answer in turn and the interrupt swap belongs
    /// to one call at a time.
    fn evaluate(
        &self,
        command: &str,
        arguments: &JsonValue,
        class: EvalClass,
    ) -> core::result::Result<JsonValue, EngineError> {
        let mut resident = self.inner.script.guard();
        let Some(resident) = resident.as_mut() else {
            return Err(EngineError::MissingCommand(command.to_string()));
        };
        let gate = self.tool_gate(class);
        if let Some(gate) = &gate {
            gate.enter();
        }
        let previous = resident.interrupt.swap(self.interrupt(class));
        let answer = dispatch(&resident.state, command, arguments);
        resident.interrupt.swap(previous);
        if let Some(gate) = gate {
            gate.leave();
        }
        answer
    }
}

// endregion: --- LuaEngine: Evaluation

// region:    --- LuaEngine: Support

impl LuaEngine {
    /// The host side one declared script's bridges answer from, reading the
    /// call's interrupt flag from `interrupt`.
    pub(super) fn bridge(&self, interrupt: InterruptCell) -> BridgeHost {
        BridgeHost {
            services: self.inner.host.clone(),
            sink: Arc::clone(&self.inner.sink),
            cwd: self.inner.cwd.clone(),
            interrupt,
            plugin_dir: None,
        }
    }

    /// Hold `state` as the script this engine evaluates, with `interrupt` the
    /// cell its bridges read the call's flag from.
    ///
    /// The declaration is the one moment the host hands the engine its script,
    /// so it is also the moment the engine learns what its eval faces run.
    pub(super) fn record_state(&self, state: ScriptState, interrupt: InterruptCell) {
        self.inner.script.record(state, interrupt);
    }

    /// The gate one evaluation of `class` takes, when the host installed one.
    fn tool_gate(&self, class: EvalClass) -> Option<ToolGate> {
        match class {
            EvalClass::Tool => self.inner.gate.clone(),
            EvalClass::Lifecycle | EvalClass::Prompt => None,
        }
    }

    /// The interrupt flag one evaluation of `class` reads.
    ///
    /// The handler classes read a flag of their own that nothing sets, so their
    /// evaluations run to completion whatever the session does.
    fn interrupt(&self, class: EvalClass) -> Arc<AtomicBool> {
        match class {
            EvalClass::Tool => self
                .inner
                .gate
                .as_ref()
                .map_or_else(|| Arc::new(AtomicBool::new(false)), ToolGate::interrupt),
            EvalClass::Lifecycle | EvalClass::Prompt => Arc::new(AtomicBool::new(false)),
        }
    }
}

// endregion: --- LuaEngine: Support

// region:    --- ClosureEvaluator

impl ClosureEvaluator for LuaEngine {
    /// The Lua backend registers no script closure, so a call answers the
    /// unavailable failure.
    fn eval_tool(
        &self,
        _name: &str,
        _args: &serde_json::Value,
    ) -> core::result::Result<serde_json::Value, RuntimeError> {
        Err(RuntimeError::Custom(
            "script tools are not available for this engine".to_string(),
        ))
    }
}

// endregion: --- ClosureEvaluator

// region:    --- Support

/// One evaluation on the resident state: bind `arguments` to the command's
/// parameters, and answer the JSON its function produced.
fn dispatch(
    state: &ScriptState,
    command: &str,
    arguments: &JsonValue,
) -> core::result::Result<JsonValue, EngineError> {
    let function = state
        .function(command)
        .ok_or_else(|| EngineError::MissingCommand(command.to_string()))?;
    let positional = positional_arguments(state, arguments, command)?;
    let answer = function
        .call::<Value>(Variadic::from(positional))
        .map_err(|error| EngineError::Lua(error.to_string()))?;
    json_of(answer).map_err(|message| EngineError::Arguments {
        command: command.to_string(),
        message,
    })
}

/// The positional values `arguments` names, in alphabetical order of their
/// names.
///
/// A declared tool's arguments are named, and the Lua function that implements
/// the tool takes them in the order it declares them. Lua gives the host no
/// signature to read back, so the values bind positionally in the alphabetical
/// order of the argument names. The order is sorted here, so it does not depend
/// on how the JSON map happens to be built: an object that keeps the order the
/// model wrote it in and one that orders its keys bind alike.
fn positional_arguments(
    state: &ScriptState,
    arguments: &JsonValue,
    command: &str,
) -> core::result::Result<Vec<Value>, EngineError> {
    let named = arguments
        .as_object()
        .ok_or_else(|| EngineError::Arguments {
            command: command.to_string(),
            message: "the arguments must be a JSON object".to_string(),
        })?;
    let mut named: Vec<(&String, &JsonValue)> = named.iter().collect();
    named.sort_by_key(|(name, _)| *name);
    named
        .into_iter()
        .map(|(_, value)| {
            state
                .lua()
                .to_value(value)
                .map_err(|error| EngineError::Arguments {
                    command: command.to_string(),
                    message: format!("an argument has no Lua form: {error}"),
                })
        })
        .collect()
}

/// `answer` as JSON, or the sentence that says why it has none.
///
/// A Lua value is data the host reads: a string, a number, a table and nil are a
/// JSON string, number, value and null alike. An empty table is JSON's empty
/// list, the one reading the declaration face uses too: Lua draws no line
/// between the list and the record.
fn json_of(answer: Value) -> core::result::Result<JsonValue, String> {
    serde_json::to_value(
        answer
            .to_serializable()
            .deny_recursive_tables(false)
            .encode_empty_tables_as_array(true),
    )
    .map_err(|error| format!("the tool's answer has no JSON form: {error}"))
}

/// Lock `cell`, recovering the value when a previous holder panicked.
fn lock<T>(cell: &Mutex<T>) -> MutexGuard<'_, T> {
    cell.lock().unwrap_or_else(|poison| poison.into_inner())
}

// endregion: --- Support

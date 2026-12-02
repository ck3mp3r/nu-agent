//! The embedded Nushell engine: one session's `EngineState`, the command
//! surface a plugin script may call, and the eval bridge onto the blocking pool.
//!
//! A plugin is Nushell, not a subset of it: the engine registers the real
//! command families — core data, filesystem, network — so a script that reaches
//! for `open`, `where`, `each`, `from json` or `http get` finds the command it
//! would find in nushell itself.
//!
//! What the engine does not register matters as much as what it does. `exec`
//! is the host's own Decl ([`crate::plugin::host`]): the session inherits the
//! host's managed spawn, not nushell's process-replacing one, so the session's
//! cancel flag reaches every child a plugin starts. `exit`, the job family,
//! `start`, `watch`, the clipboard, input and index families own processes and
//! terminals a plugin has no business owning: none of them is named in
//! [`register_surface`], so none of them exists in a session's state. The one
//! process family registered is `run-external`, which `^binary` compiles to.
//!
//! Per-session isolation is by construction. One engine owns one `EngineState`
//! and one `Stack`, so a session's declarations, variables and env are its own.
//! `$env.X = …` lands in that `Stack`; the host process environment is never
//! touched.
//!
//! A session's env starts as a copy of the host process environment, the way
//! nushell's own startup converts it, so a plugin reads the same markers the host
//! shell exports. The copy is one way: a plugin sees the host's variables, and
//! nothing a plugin writes ever reaches the host.
//!
//! Evaluation is synchronous, because nushell's is. [`EmbeddedEngine::eval_script`]
//! is the host's async face on it: it moves the sync eval onto the blocking pool
//! ([`on_pool`]), so no runtime thread ever parks inside a plugin script.
//!
//! Cancellation is the session's own flag. The engine checks it at the start of
//! every top-level pipeline, which is the command boundary the engine owns;
//! nushell checks it at its own loop and call boundaries.

// region:    --- Modules

mod session;
mod surface;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use nu_protocol::engine::{Closure, Stack, StateWorkingSet};
use nu_protocol::{CompileError, ShellError, Signals, Span, Spanned, Value};

use super::declaration::{MANIFEST_COMMAND, ScriptDeclarations};
use super::host::{HostLog, HostServices, LogSink};
use crate::session::blocking::{PoolError, on_pool};
use crate::tools::closure::ClosureEvaluator;

use self::session::{SessionEngine, call_command, run_script};
use self::surface::register_surface;

// endregion: --- Modules

// region:    --- Constants

/// The env var every cwd-relative command resolves against.
const CWD_VAR: &str = "PWD";

// endregion: --- Constants

// region:    --- Types

/// A session's Nushell: its own declarations, variables and env, in-process.
///
/// Cheap to clone: every clone reaches the same session state, which is what a
/// host wants when it hands one engine to more than one seam.
#[derive(Clone)]
pub struct EmbeddedEngine {
    session: Arc<SessionEngine>,
}

/// What may interrupt a plugin evaluation.
///
/// The class is read once per eval, at the one chokepoint every plugin
/// evaluation passes: the state's [`Signals`] is swapped for the class's own for
/// the length of the call and restored afterwards.
///
/// A turn cancel may interrupt what the turn itself started — a plugin tool call
/// — and nothing else. The handler evaluations that settle a turn's beats finish,
/// whatever the turn they serve does: a beat taken by its own turn is a turn that
/// ends without its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvalClass {
    /// A plugin tool call: the turn-scoped interrupt flag.
    Tool,
    /// A lifecycle handler settling a beat: never interruptible.
    Lifecycle,
    /// A prompt filter's augmentation: never interruptible.
    Prompt,
}

/// The turn's interrupt gate: the flag a plugin tool's `exec` reads, and the
/// in-flight accounting that decides when the flag may be cleared.
///
/// The flag is turn-scoped, but a turn can end before the calls it started do: a
/// cancel answers the turn while its plugin tool call — and the `exec` child that
/// call started — are still running. Clearing the flag at the turn's scope exit
/// would disarm the very kill the cancel raised. So the scope exit only records
/// the intent when a call is in flight, and the last call to finish performs the
/// clear. The interrupt outlives its turn; it never outlives its consumers.
#[derive(Clone, Default)]
pub(crate) struct ToolGate {
    interrupt: Arc<AtomicBool>,
    state: Arc<Mutex<GateState>>,
}

/// The gate's accounting: how many tool evaluations are running, and whether a
/// turn's scope exit asked for the flag to be cleared once they are done.
#[derive(Default)]
struct GateState {
    in_flight: usize,
    pending_clear: bool,
}

impl ToolGate {
    /// A gate whose flag starts clear.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The flag itself: the `Signals` source a tool evaluation reads.
    pub(crate) fn interrupt(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.interrupt)
    }

    /// Take the gate for one tool evaluation.
    pub(crate) fn enter(&self) {
        lock(&self.state).in_flight += 1;
    }

    /// Release the gate, clearing the flag when this was the last evaluation and
    /// a turn's scope exit is waiting for it.
    pub(crate) fn leave(&self) {
        let mut state = lock(&self.state);
        state.in_flight = state.in_flight.saturating_sub(1);
        if state.in_flight == 0 && state.pending_clear {
            state.pending_clear = false;
            self.interrupt.store(false, Ordering::Relaxed);
        }
    }

    /// The turn's scope exits: clear the flag now, or — when the turn's own calls
    /// are still running — ask the last of them to clear it.
    pub(crate) fn turn_exit(&self) {
        let mut state = lock(&self.state);
        if state.in_flight == 0 {
            self.interrupt.store(false, Ordering::Relaxed);
        } else {
            state.pending_clear = true;
        }
    }
}

/// Why the session's engine did not answer.
///
/// [`ShellError`] is 192 bytes, which trips the `result_large_err` lint on every
/// `Result` the engine answers. The two variants that carry one box it, so the
/// error stays pointer-sized.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The plugin script could not be read from its own path.
    #[error("the plugin script `{path}` could not be read: {message}")]
    Read {
        /// The script the host tried to read.
        path: String,
        /// Why the read failed.
        message: String,
    },
    /// The session's command surface could not be committed to its state.
    #[error("the plugin surface cannot be committed to the session: {0}")]
    Surface(#[source] Box<ShellError>),
    /// The script did not parse, or did not evaluate.
    #[error("the plugin did not evaluate: {0}")]
    Eval(#[source] Box<ShellError>),
    /// A pipeline of the script, or a `def` body in it, did not compile to IR.
    #[error("the plugin did not compile: {0}")]
    Compile(#[from] CompileError),
    /// The script defines no command the manifest declared.
    #[error("the plugin defines no command `{0}`")]
    MissingCommand(String),
    /// A declared tool's arguments do not fit the command that implements it.
    #[error("the declared tool `{command}` cannot take these arguments: {message}")]
    Arguments {
        /// The declared tool whose call could not be built.
        command: String,
        /// Why the arguments do not fit the command's parameters.
        message: String,
    },
    /// The blocking pool did not answer.
    #[error("the plugin's eval never ran: {0}")]
    Pool(#[from] PoolError),
    /// A handler did not answer within its deadline.
    #[error("the plugin handler did not answer within {0:?}")]
    Deadline(Duration),
}

/// What the engine's own constructs answer.
pub type Result<T> = core::result::Result<T, EngineError>;

// endregion: --- Types

// region:    --- EngineError: Constructors

impl EngineError {
    /// The script did not parse, or did not evaluate.
    fn eval(error: ShellError) -> Self {
        Self::Eval(Box::new(error))
    }
}

// endregion: --- EngineError: Constructors

// region:    --- EmbeddedEngine: Constructors

impl EmbeddedEngine {
    /// Build a session's engine in `cwd`, with `signals` as its interrupt source
    /// and `host` as the services its host Decls read.
    ///
    /// The session's env starts as a copy of the host process environment, with
    /// the cwd as `$env.PWD`. The whole environment is handed over, not only the
    /// `PATH` and `HOME` a child needs: `run-external` builds a child's
    /// environment from the session's stack alone, and a plugin's guard keys on
    /// the markers the host shell exports (`HERDR_PANE_ID`, `REX_BLOCK`), so a
    /// marker the session never receives is a guard that silently no-ops.
    ///
    /// The handover is read-only and one way: a plugin sees every variable the
    /// host exports, and what a plugin writes to its own `$env` stays in the
    /// session's stack.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Surface`] when the registered command surface
    /// cannot be committed to the session's state.
    pub fn new(cwd: impl Into<PathBuf>, signals: Signals, host: HostServices) -> Result<Self> {
        Self::with_log_sink(cwd, signals, host, HostLog, None)
    }

    /// Build an engine whose tool evaluations take `gate`.
    ///
    /// The gate is what makes the session's tool interrupt turn-scoped: every
    /// tool evaluation takes it, and the turn's scope exit either clears the flag
    /// or leaves the clear to the last call still running.
    pub(crate) fn new_gated(
        cwd: impl Into<PathBuf>,
        signals: Signals,
        host: HostServices,
        gate: ToolGate,
    ) -> Result<Self> {
        Self::with_log_sink(cwd, signals, host, HostLog, Some(gate))
    }

    /// Build a session's engine whose `log` Decl hands each line to `sink`.
    ///
    /// This is the seam `new` takes with the production sink. A test passes its
    /// own sink and asserts on what the session's `log` call recorded, so no test
    /// depends on the one-logger-per-process `log` registry or on test ordering.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Surface`] when the registered command surface
    /// cannot be committed to the session's state.
    pub(crate) fn with_log_sink<S: LogSink>(
        cwd: impl Into<PathBuf>,
        signals: Signals,
        host: HostServices,
        sink: S,
        gate: Option<ToolGate>,
    ) -> Result<Self> {
        let cwd = cwd.into();
        let mut state = nu_cmd_lang::create_default_context();
        let delta = {
            let mut working_set = StateWorkingSet::new(&state);
            register_surface(&mut working_set, &host, sink);
            working_set.render()
        };
        state
            .merge_delta(delta)
            .map_err(|error| EngineError::Surface(Box::new(error)))?;
        state.set_signals(signals.clone());
        // The tool class's own interrupt source: the signals the session was built
        // with. Every tool evaluation re-injects it, so no class's signals outlive
        // the evaluation that set them.
        let tool_signals = signals;

        let mut stack = Stack::new();
        seed_host_env(&mut stack);
        stack.add_env_var(
            CWD_VAR.to_string(),
            Value::string(cwd.to_string_lossy(), Span::unknown()),
        );

        Ok(Self {
            session: Arc::new(SessionEngine {
                state: Mutex::new(state),
                stack: Mutex::new(stack),
                tool_signals,
                gate,
            }),
        })
    }
}

// endregion: --- EmbeddedEngine: Constructors

// region:    --- EmbeddedEngine: Evaluation

impl EmbeddedEngine {
    /// Run `source` as a plugin script and answer what it produced.
    ///
    /// The eval itself is synchronous, because nushell's is; this face hands it
    /// to the blocking pool, so no runtime thread ever parks inside a plugin.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError`] when the script does not parse, when a pipeline
    /// does not compile, when the script does not evaluate, when the session's
    /// cancel flag is set, or when the blocking pool does not answer.
    pub async fn eval_script(&self, source: &str) -> Result<Value> {
        let session = Arc::clone(&self.session);
        let source = source.to_string();
        on_pool(move || session.evaluate_script(&source)).await?
    }

    /// Call the plugin's own command `command` with `arguments`, and answer what
    /// it produced.
    ///
    /// This is the tool seam: a manifest declares a tool and its JSON-schema
    /// parameters, the host hands the model's JSON arguments here, and the
    /// engine binds them to the declared command's positional parameters in the
    /// order the script wrote them. The engine's own `SyntaxShape`s never leave
    /// this crate.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::MissingCommand`] when the script defines no such
    /// command, [`EngineError::Arguments`] when the arguments do not fit the
    /// command's parameters, or another [`EngineError`] when the call does not
    /// evaluate.
    /// `class` decides what may interrupt the call: the state's [`Signals`] is
    /// swapped for the class's own for the length of the evaluation, under the
    /// lock the evaluation already holds, and restored afterwards. A tool call
    /// reads the turn's interrupt flag, so a cancelled turn still kills the
    /// process group its call started; a handler reads a flag nothing sets, so a
    /// turn cancel never takes a beat of its own with it.
    pub(crate) async fn eval_tool(
        &self,
        command: &str,
        arguments: serde_json::Value,
        class: EvalClass,
    ) -> Result<serde_json::Value> {
        let session = Arc::clone(&self.session);
        let command = command.to_string();
        on_pool(move || session.evaluate_tool(&command, &arguments, class)).await?
    }

    /// Call a lifecycle handler and answer what it produced, bounded by
    /// `timeout` of wall-clock time.
    ///
    /// A handler observes; it never holds a turn. The deadline is what keeps
    /// that true for a script that never returns: the call above is the same
    /// tool seam, and the wrapper bounds the wait rather than the work.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Deadline`] when the handler is still running at
    /// `timeout`, and any [`EngineError`] the call itself answers.
    pub(crate) async fn eval_handler(
        &self,
        command: &str,
        arguments: serde_json::Value,
        timeout: Duration,
    ) -> Result<serde_json::Value> {
        match tokio::time::timeout(
            timeout,
            self.eval_tool(command, arguments, EvalClass::Lifecycle),
        )
        .await
        {
            Ok(answer) => answer,
            Err(_elapsed) => Err(EngineError::Deadline(timeout)),
        }
    }
}

// endregion: --- EmbeddedEngine: Evaluation

// region:    --- EmbeddedEngine: Declarations

impl EmbeddedEngine {
    /// Read the plugin script at `script` and answer the declarations it makes:
    /// the record its `plugin_manifest` command returns, and the name of every
    /// command it defines.
    ///
    /// The script is loaded from its own path, not from a bare string: the parser
    /// keeps that path as the base its `use` statements resolve against, so a
    /// plugin's `use helpers.nu *` finds the `helpers.nu` beside its `mod.nu`.
    ///
    /// Parsing and evaluation are nushell's own synchronous work, so this face is
    /// synchronous too: the host runs it on the blocking pool
    /// ([`crate::plugin::PluginHost`]), never on a runtime thread.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Read`] when the script cannot be read, any
    /// [`EngineError`] when the script does not parse or does not evaluate, and
    /// [`EngineError::MissingCommand`] when the script defines no
    /// `plugin_manifest` command.
    pub(crate) fn declarations(&self, script: &Path) -> Result<ScriptDeclarations> {
        let source = std::fs::read_to_string(script).map_err(|error| EngineError::Read {
            path: script.display().to_string(),
            message: error.to_string(),
        })?;
        let commands = {
            let mut state = lock(&self.session.state);
            let mut stack = lock(&self.session.stack);
            let (_answer, commands) = run_script(&mut state, &mut stack, &source, Some(script))?;
            commands
        };
        let manifest = {
            let state = lock(&self.session.state);
            let stack = lock(&self.session.stack);
            call_command(&state, &stack, MANIFEST_COMMAND, &serde_json::json!({}))?
        };
        Ok(ScriptDeclarations { manifest, commands })
    }
}

// endregion: --- EmbeddedEngine: Declarations

// region:    --- ClosureEvaluator

impl ClosureEvaluator for EmbeddedEngine {
    fn get_span_contents(&self, span: Span) -> core::result::Result<Vec<u8>, String> {
        let state = lock(&self.session.state);
        Ok(state.get_span_contents(span).to_vec())
    }

    fn eval_closure(
        &self,
        closure: &Spanned<Closure>,
        positional: Vec<Value>,
        input: Option<Value>,
    ) -> core::result::Result<Value, String> {
        self.session
            .evaluate_closure(closure, positional, input)
            .map_err(|error| error.to_string())
    }
}

// endregion: --- ClosureEvaluator

// region:    --- Support

/// Lock `cell`, recovering the value when a previous holder panicked.
fn lock<T>(cell: &Mutex<T>) -> MutexGuard<'_, T> {
    cell.lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Hand the host process's env to `stack`, as nushell itself does at startup.
///
/// `vars_os` and not `vars`: a pair that is not valid UTF-8 is read lossily or
/// skipped, never a panic. A name that is not valid UTF-8 has no session
/// spelling, so the pair is skipped; `$env.PWD` is set by the caller afterwards,
/// so the cwd argument wins over the host's own `PWD`.
fn seed_host_env(stack: &mut Stack) {
    for (name, value) in std::env::vars_os() {
        let Ok(name) = name.into_string() else {
            continue;
        };
        let value = value
            .into_string()
            .unwrap_or_else(|value| value.to_string_lossy().into_owned());
        stack.add_env_var(name, Value::string(value, Span::unknown()));
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/plugin/engine.rs"]
mod engine_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/env.rs"]
mod env_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/plugin/engine_integration.rs"]
mod engine_integration_test;

// endregion: --- Tests

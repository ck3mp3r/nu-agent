//! The construction funnel every session's engine is built through.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use nu_protocol::engine::{Stack, StateWorkingSet};
use nu_protocol::{Signals, Span, Value};

use super::EmbeddedEngine;
use super::error::{EngineError, Result};
use super::gate::ToolGate;
use super::session::SessionEngine;
use super::surface::register_surface;
use crate::plugin::host::{HostLog, HostServices, LogSink};

// endregion: --- Modules

// region:    --- Constants

/// The env var every cwd-relative command resolves against.
const CWD_VAR: &str = "PWD";

// endregion: --- Constants

// region:    --- EmbeddedEngine: Constructors

impl EmbeddedEngine {
    /// Build a session's engine in `cwd`, with `host` as the services its host
    /// Decls read.
    ///
    /// The engine carries no interrupt source of its own: every evaluation reads a
    /// signal nothing sets, so no turn cancels one. The host's own engines carry
    /// the turn's gate instead.
    ///
    /// The session's env starts as a copy of the host process environment, with
    /// the cwd as `$env.PWD` on the stack and on the engine state alike. The
    /// whole environment is handed over, not only the `PATH` and `HOME` a child
    /// needs: `run-external` builds a child's environment from the session's stack
    /// alone, and a plugin's guard keys on the markers the host shell exports
    /// (`HERDR_PANE_ID`, `REX_BLOCK`), so a missing marker is a guard that no-ops.
    ///
    /// The handover is read-only and one way: a plugin sees every variable the
    /// host exports, and what a plugin writes to its own `$env` stays in the
    /// session's stack.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Surface`] when the registered command surface
    /// cannot be committed to the session's state.
    pub fn new(cwd: impl Into<PathBuf>, host: HostServices) -> Result<Self> {
        Self::with_log_sink(cwd, Signals::empty(), host, HostLog, None)
    }

    /// Build an engine whose tool evaluations take `gate`.
    ///
    /// The gate is what makes the session's tool interrupt turn-scoped: every
    /// tool evaluation takes it, and the turn's scope exit either clears the flag
    /// or leaves the clear to the last call still running. The interrupt flag the
    /// gate holds becomes the engine's own `Signals` here, so a caller outside the
    /// engine never builds one.
    pub(crate) fn new_gated(
        cwd: impl Into<PathBuf>,
        host: HostServices,
        gate: ToolGate,
    ) -> Result<Self> {
        let signals = Signals::new(gate.interrupt());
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
    pub(crate) fn with_log_sink<S: LogSink + Clone>(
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

        // `http` reads its TLS provider from nu-command's own process global, and
        // fails every request when nothing installed one. The first install wins,
        // so a host that set its own provider keeps it.
        nu_command::tls::CRYPTO_PROVIDER.default();

        let mut stack = Stack::new();
        seed_host_env(&mut stack);
        let pwd = Value::string(cwd.to_string_lossy(), Span::unknown());
        stack.add_env_var(CWD_VAR.to_string(), pwd.clone());
        // The state carries the same cwd: `http` and const path commands read
        // the state alone, the stack-served commands read the stack.
        state.add_env_var(CWD_VAR.to_string(), pwd);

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

// region:    --- Support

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

//! The `log` bridge: one line from a script into the host's log sink.
//!
//! The sink is the backend-neutral half: every script backend hands its lines to
//! a [`LogSink`], and the level each line was written at is the one
//! [`parse_level`] reads. Only the Nushell `log` Decl is the engine's own.

// region:    --- Modules

#[cfg(feature = "plugin-nu")]
use nu_engine::CallExt;
#[cfg(feature = "plugin-nu")]
use nu_protocol::engine::{Call, Command, EngineState, Stack};
#[cfg(feature = "plugin-nu")]
use nu_protocol::{Category, PipelineData, ShellError, Signature, SyntaxShape, Type};

#[cfg(feature = "plugin-nu")]
use super::failure;

// endregion: --- Modules

// region:    --- Types

/// Where a script's `log` line lands.
///
/// The seam takes the sink as a type parameter, so a test captures the lines by
/// injection. The `log` facade installs one logger per process and silently drops
/// a second install, so a capture that depends on the registry competes with every
/// other test in the shared binary; an injected sink does not.
///
/// The sink itself carries no `Clone`: a backend holds one behind an `Arc`, and
/// only the Nushell Decl needs to clone what it was built with.
pub(crate) trait LogSink: Send + Sync + 'static {
    fn record_log(&self, level: log::Level, message: &str);
}

/// The production sink: one record in the `log` crate, tagged as a plugin's.
///
/// The sink is the crate, not a surface, so the TUI log pane and the audit
/// tooling render a plugin's line exactly as they render the host's own.
#[derive(Clone)]
pub(crate) struct HostLog;

impl LogSink for HostLog {
    fn record_log(&self, level: log::Level, message: &str) {
        log::log!(target: "plugin", level, "{message}");
    }
}

/// The `log` Decl: one line from a script into the sink it was built with.
#[cfg(feature = "plugin-nu")]
#[derive(Clone)]
pub(super) struct LogDecl<S> {
    sink: S,
}

// endregion: --- Types

// region:    --- Level

/// The log level a script names, or `None` when it names none.
///
/// Every backend reads a script's level name here, so `warn` is one level for the
/// Nushell Decl and for the Lua bridge alike.
pub(crate) fn parse_level(name: &str) -> Option<log::Level> {
    name.parse::<log::Level>().ok()
}

// endregion: --- Level

// region:    --- LogDecl

#[cfg(feature = "plugin-nu")]
impl<S> LogDecl<S> {
    pub(super) fn new(sink: S) -> Self {
        Self { sink }
    }
}

#[cfg(feature = "plugin-nu")]
impl<S: LogSink + Clone> Command for LogDecl<S> {
    fn name(&self) -> &str {
        "log"
    }

    fn signature(&self) -> Signature {
        Signature::build("log")
            .required(
                "level",
                SyntaxShape::String,
                "The log level: error, warn, info, debug or trace.",
            )
            .required("message", SyntaxShape::String, "The line to write.")
            .input_output_types(vec![(Type::Nothing, Type::Nothing)])
            .category(Category::Experimental)
    }

    fn description(&self) -> &str {
        "Write one line to the host's log sink."
    }

    fn run(
        &self,
        engine_state: &EngineState,
        stack: &mut Stack,
        call: &Call,
        _input: PipelineData,
    ) -> Result<PipelineData, ShellError> {
        let level: String = call.req(engine_state, stack, 0)?;
        let message: String = call.req(engine_state, stack, 1)?;
        let level = parse_level(&level)
            .ok_or_else(|| *failure(call.head, format!("`{level}` is not a log level")))?;
        self.sink.record_log(level, &message);
        Ok(PipelineData::empty())
    }
}

// endregion: --- LogDecl

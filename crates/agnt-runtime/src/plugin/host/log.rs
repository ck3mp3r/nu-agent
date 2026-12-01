//! The `log` bridge: one line from a script into the host's log sink.

// region:    --- Modules

use nu_engine::CallExt;
use nu_protocol::engine::{Call, Command, EngineState, Stack};
use nu_protocol::{Category, PipelineData, ShellError, Signature, SyntaxShape, Type};

use super::failure;

// endregion: --- Modules

// region:    --- Types

/// Where a script's `log` line lands.
///
/// The seam takes the sink as a type parameter, so a test captures the lines by
/// injection. The `log` facade installs one logger per process and silently drops
/// a second install, so a capture that depends on the registry competes with every
/// other test in the shared binary; an injected sink does not.
pub(crate) trait LogSink: Clone + Send + Sync + 'static {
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
#[derive(Clone)]
pub(super) struct LogDecl<S> {
    sink: S,
}

// endregion: --- Types

// region:    --- LogDecl

impl<S> LogDecl<S> {
    pub(super) fn new(sink: S) -> Self {
        Self { sink }
    }
}

impl<S: LogSink> Command for LogDecl<S> {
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
        let level = level
            .parse::<log::Level>()
            .map_err(|_| *failure(call.head, format!("`{level}` is not a log level")))?;
        self.sink.record_log(level, &message);
        Ok(PipelineData::empty())
    }
}

// endregion: --- LogDecl

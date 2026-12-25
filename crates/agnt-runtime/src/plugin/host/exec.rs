//! The `exec` bridge: one command line through the platform shell, in a managed
//! child process.
//!
//! The spawn, the poll and the kill are [`crate::plugin::exec_core`]'s; this Decl
//! is the Nushell face over them — it reads the call's arguments, the session's
//! cwd and its interrupt flag, and answers the record a script reads.

// region:    --- Modules

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use nu_engine::CallExt;
use nu_protocol::engine::{Call, Command, EngineState, Stack};
use nu_protocol::{
    Category, PipelineData, Record, ShellError, Signature, Span, SyntaxShape, Type, Value,
};

use crate::plugin::exec_core::{self, DEFAULT_EXEC_TIMEOUT, ExecError, ManagedCall};

use super::failure;

// endregion: --- Modules

// region:    --- Types

/// One command line through the platform shell, in a managed child.
#[derive(Clone)]
pub(super) struct ExecDecl;

// endregion: --- Types

// region:    --- ExecDecl

impl Command for ExecDecl {
    fn name(&self) -> &str {
        "exec"
    }

    fn signature(&self) -> Signature {
        Signature::build("exec")
            .required(
                "command",
                SyntaxShape::String,
                "The command line to run through the platform shell.",
            )
            .named(
                "timeout",
                SyntaxShape::Int,
                "Wall-clock seconds the call may take.",
                Some('t'),
            )
            .input_output_types(vec![(Type::Nothing, Type::Any)])
            .category(Category::System)
    }

    fn description(&self) -> &str {
        "Run a command line in a managed child process."
    }

    fn extra_description(&self) -> &str {
        "On Unix the child leads its own process group. A cancelled turn or an expired deadline kills the whole group, so no process the command started survives it. Elsewhere the child leads no group and no kill signal is sent: the call drains the streams and waits for the child to exit, and a process the command started can outlive the call."
    }

    fn run(
        &self,
        engine_state: &EngineState,
        stack: &mut Stack,
        call: &Call,
        _input: PipelineData,
    ) -> Result<PipelineData, ShellError> {
        let command_line: String = call.req(engine_state, stack, 0)?;
        let timeout: Option<i64> = call.get_flag(engine_state, stack, "timeout")?;
        let timeout = timeout
            .and_then(|seconds| u64::try_from(seconds).ok())
            .map_or(DEFAULT_EXEC_TIMEOUT, Duration::from_secs);
        let managed = ManagedCall {
            command_line,
            cwd: engine_state.cwd(Some(stack))?.into(),
            timeout,
        };
        let interrupt = engine_state
            .signals()
            .interrupt_flag()
            .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));

        let output = exec_core::run_managed(&managed, &interrupt)
            .map_err(|error| *self.failure(call.head, error))?;
        let mut result = Record::new();
        result.push("exit_code", Value::int(output.exit_code, call.head));
        result.push("stdout", Value::string(output.stdout, call.head));
        result.push("stderr", Value::string(output.stderr, call.head));
        Ok(PipelineData::Value(Value::record(result, call.head), None))
    }
}

impl ExecDecl {
    /// The failure the script reads for `error`, at `span`.
    ///
    /// A killed call answers the interrupted failure the session's own cancel
    /// raises, and every other failure answers the core's sentence.
    fn failure(&self, span: Span, error: ExecError) -> Box<ShellError> {
        match error {
            ExecError::Interrupted => Box::new(ShellError::Interrupted { span }),
            ExecError::Failed(message) => failure(span, message),
        }
    }
}

// endregion: --- ExecDecl

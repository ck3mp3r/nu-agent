//! The `exec` bridge: one command line through the platform shell, in a managed
//! child process.

// region:    --- Modules

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command as Process, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use nu_engine::CallExt;
use nu_protocol::engine::{Call, Command, EngineState, Stack};
use nu_protocol::{
    Category, PipelineData, Record, ShellError, Signals, Signature, Span, SyntaxShape, Type, Value,
};

use super::failure;

// endregion: --- Modules

// region:    --- Constants

/// How long one `exec` call may take when the script sets no `--timeout`.
const DEFAULT_EXEC_TIMEOUT: Duration = Duration::from_secs(120);

/// How long one poll waits before the session's interrupt flag is read again.
const EXEC_POLL: Duration = Duration::from_millis(20);

/// How long the pipes may stay open after the process group was killed.
const EXEC_DRAIN_GRACE: Duration = Duration::from_secs(1);

// endregion: --- Constants

// region:    --- Types

/// One managed shell-out call, as the Decl runs it.
struct ManagedCall {
    command_line: String,
    cwd: PathBuf,
    timeout: Duration,
    signals: Signals,
    span: Span,
}

/// What one managed call produced.
struct ExecOutput {
    exit_code: i64,
    stdout: String,
    stderr: String,
}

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
            signals: engine_state.signals().clone(),
            span: call.head,
        };

        let output = self.run_managed(managed).map_err(|error| *error)?;
        let mut result = Record::new();
        result.push("exit_code", Value::int(output.exit_code, call.head));
        result.push("stdout", Value::string(output.stdout, call.head));
        result.push("stderr", Value::string(output.stderr, call.head));
        Ok(PipelineData::Value(Value::record(result, call.head), None))
    }
}

impl ExecDecl {
    /// Run one call under its deadline and the session's interrupt flag.
    fn run_managed(&self, call: ManagedCall) -> core::result::Result<ExecOutput, Box<ShellError>> {
        let deadline = Instant::now() + call.timeout;
        let mut child = shell_command(&call.command_line)
            .current_dir(&call.cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                failure(
                    call.span,
                    format!("cannot start `{}`: {error}", call.command_line),
                )
            })?;
        let process_group = child.id();

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| failure(call.span, "cannot capture the command's stdout".to_string()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| failure(call.span, "cannot capture the command's stderr".to_string()))?;
        let (finished_tx, finished) = mpsc::channel();
        spawn_reader(stdout, true, finished_tx.clone());
        spawn_reader(stderr, false, finished_tx);

        let mut stdout = None;
        let mut stderr = None;
        while stdout.is_none() || stderr.is_none() {
            if let Err(interrupted) = call.signals.check(&call.span) {
                return Err(stop(
                    &mut child,
                    process_group,
                    &finished,
                    Box::new(interrupted),
                ));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(stop(&mut child, process_group, &finished, expired(&call)));
            }
            match finished.recv_timeout(remaining.min(EXEC_POLL)) {
                Ok((true, text)) => stdout = Some(text),
                Ok((false, text)) => stderr = Some(text),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        // Both streams reached EOF. The child may still run: a command can close
        // its outputs and keep going, so the wall clock and the session's flag
        // cover this wait too — the reap is bounded like every other step.
        let status = loop {
            if let Err(interrupted) = call.signals.check(&call.span) {
                return Err(stop(
                    &mut child,
                    process_group,
                    &finished,
                    Box::new(interrupted),
                ));
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {}
                Err(error) => {
                    return Err(failure(
                        call.span,
                        format!("cannot wait for the child: {error}"),
                    ));
                }
            }
            if Instant::now() >= deadline {
                return Err(stop(&mut child, process_group, &finished, expired(&call)));
            }
            std::thread::sleep(EXEC_POLL);
        };
        Ok(ExecOutput {
            exit_code: status.code().map_or(-1, i64::from),
            stdout: stdout.unwrap_or_default(),
            stderr: stderr.unwrap_or_default(),
        })
    }
}

// endregion: --- ExecDecl

// region:    --- Support

/// The error one call reports when its wall clock runs out.
fn expired(call: &ManagedCall) -> Box<ShellError> {
    failure(
        call.span,
        format!(
            "`{}` did not finish within {} seconds",
            call.command_line,
            call.timeout.as_secs()
        ),
    )
}

/// Kill the call's process group, drain what the dead group wrote, and answer
/// `error`.
///
/// The child is still unreaped here, so its pid — the group id — cannot have
/// been recycled while the kill runs.
fn stop(
    child: &mut Child,
    process_group: u32,
    finished: &Receiver<(bool, String)>,
    error: Box<ShellError>,
) -> Box<ShellError> {
    kill_process_group(process_group);
    let deadline = Instant::now() + EXEC_DRAIN_GRACE;
    for _ in 0..2 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() || finished.recv_timeout(remaining).is_err() {
            break;
        }
    }
    let _ = child.wait();
    error
}

/// Read `pipe` to EOF on its own thread, so neither stream can block the other
/// while the call polls the session's flag.
fn spawn_reader<R: Read + Send + 'static>(
    mut pipe: R,
    is_stdout: bool,
    finished: mpsc::Sender<(bool, String)>,
) {
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = pipe.read_to_string(&mut text);
        let _ = finished.send((is_stdout, text));
    });
}

/// `command_line` in the platform shell, leading a process group of its own.
#[cfg(unix)]
fn shell_command(command_line: &str) -> Process {
    use std::os::unix::process::CommandExt;

    let mut command = Process::new("sh");
    command.arg("-c").arg(command_line);
    // The shell leads its own group, so the kill reaches every process the
    // command spawned, not just the shell.
    command.process_group(0);
    command
}

/// `command_line` in the platform shell.
#[cfg(not(unix))]
fn shell_command(command_line: &str) -> Process {
    let mut command = Process::new("cmd");
    command.arg("/C").arg(command_line);
    command
}

/// Signal every process in the group the child leads. The agent process is not
/// a member of that group, so the negative pid can never reach it.
#[cfg(unix)]
fn kill_process_group(process_group: u32) {
    // SAFETY: `kill` reads only its arguments. The group id is the pid of the
    // unreaped child, which `process_group(0)` made the group leader.
    let _ = unsafe { libc::kill(-(process_group as libc::pid_t), libc::SIGKILL) };
}

/// Without process groups the child kill is all that is available.
#[cfg(not(unix))]
fn kill_process_group(_process_group: u32) {}

// endregion: --- Support

//! The managed shell-out: one command line through the platform shell, in a
//! child the host owns.
//!
//! The child leads its own process group on Unix, so a kill reaches every
//! process the command started; the call polls under a wall-clock deadline and
//! reads the caller's interrupt flag between polls, so a cancelled call kills
//! the whole group instead of leaving a child behind. The pattern mirrors the
//! `nu` builtin tool (`crate::tools::handler::nu`), adapted to a synchronous
//! call: there is no runtime task to drop, so the poll loop is the kill's only
//! trigger.
//!
//! What may interrupt is the caller's: the flag and the deadline are parameters,
//! and a failure is a sentence the caller's own error family carries. Each
//! backend's `exec` bridge is then the thin face over this one core — the
//! Nushell Decl ([`crate::plugin::host`]) and the Lua bridge
//! ([`crate::plugin::lua`]) share the spawn, the poll and the kill.

// region:    --- Modules

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command as Process, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

// endregion: --- Modules

// region:    --- Constants

/// How long one managed call may take when the caller sets no deadline.
pub(crate) const DEFAULT_EXEC_TIMEOUT: Duration = Duration::from_secs(120);

/// How long one poll waits before the interrupt flag is read again.
const EXEC_POLL: Duration = Duration::from_millis(20);

/// How long the pipes may stay open after the process group was killed.
const EXEC_DRAIN_GRACE: Duration = Duration::from_secs(1);

// endregion: --- Constants

// region:    --- Types

/// One managed shell-out call.
pub(crate) struct ManagedCall {
    /// The command line, run through the platform shell.
    pub(crate) command_line: String,
    /// The directory the shell starts in.
    pub(crate) cwd: PathBuf,
    /// The wall clock the call is bounded by.
    pub(crate) timeout: Duration,
}

/// What one managed call produced.
pub(crate) struct ExecOutput {
    /// The child's exit code, or -1 when a signal ended it.
    pub(crate) exit_code: i64,
    /// Everything the child wrote to stdout.
    pub(crate) stdout: String,
    /// Everything the child wrote to stderr.
    pub(crate) stderr: String,
}

/// Why one managed call produced no output.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ExecError {
    /// The interrupt flag was raised: the group was killed and drained.
    #[error("the call was interrupted")]
    Interrupted,
    /// The call failed; the sentence says why.
    #[error("{0}")]
    Failed(String),
}

// endregion: --- Types

// region:    --- Functions

/// Run `call` under its deadline and `interrupt`.
///
/// # Errors
///
/// Returns [`ExecError::Interrupted`] when `interrupt` was raised, and
/// [`ExecError::Failed`] when the command could not be started, could not be
/// waited for, or ran past its deadline — the group is killed and drained
/// before either answer.
pub(crate) fn run_managed(
    call: &ManagedCall,
    interrupt: &AtomicBool,
) -> core::result::Result<ExecOutput, ExecError> {
    let deadline = Instant::now() + call.timeout;
    let mut child = shell_command(&call.command_line)
        .current_dir(&call.cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            ExecError::Failed(format!("cannot start `{}`: {error}", call.command_line))
        })?;
    let process_group = child.id();

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ExecError::Failed("cannot capture the command's stdout".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| ExecError::Failed("cannot capture the command's stderr".to_string()))?;
    let (finished_tx, finished) = mpsc::channel();
    spawn_reader(stdout, true, finished_tx.clone());
    spawn_reader(stderr, false, finished_tx);

    let mut stdout = None;
    let mut stderr = None;
    while stdout.is_none() || stderr.is_none() {
        if interrupted(interrupt) {
            return Err(stop(
                &mut child,
                process_group,
                &finished,
                ExecError::Interrupted,
            ));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(stop(&mut child, process_group, &finished, expired(call)));
        }
        match finished.recv_timeout(remaining.min(EXEC_POLL)) {
            Ok((true, text)) => stdout = Some(text),
            Ok((false, text)) => stderr = Some(text),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    // Both streams reached EOF. The child may still run: a command can close
    // its outputs and keep going, so the wall clock and the interrupt flag
    // cover this wait too — the reap is bounded like every other step.
    let status = loop {
        if interrupted(interrupt) {
            return Err(stop(
                &mut child,
                process_group,
                &finished,
                ExecError::Interrupted,
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                return Err(ExecError::Failed(format!(
                    "cannot wait for the child: {error}"
                )));
            }
        }
        if Instant::now() >= deadline {
            return Err(stop(&mut child, process_group, &finished, expired(call)));
        }
        std::thread::sleep(EXEC_POLL);
    };
    Ok(ExecOutput {
        exit_code: status.code().map_or(-1, i64::from),
        stdout: stdout.unwrap_or_default(),
        stderr: stderr.unwrap_or_default(),
    })
}

// endregion: --- Functions

// region:    --- Support

/// Whether the caller raised its interrupt flag.
fn interrupted(flag: &AtomicBool) -> bool {
    flag.load(Ordering::Relaxed)
}

/// The failure one call reports when its wall clock runs out.
fn expired(call: &ManagedCall) -> ExecError {
    ExecError::Failed(format!(
        "`{}` did not finish within {} seconds",
        call.command_line,
        call.timeout.as_secs()
    ))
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
    error: ExecError,
) -> ExecError {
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
/// while the call polls the interrupt flag.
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

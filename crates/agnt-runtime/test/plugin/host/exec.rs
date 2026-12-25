//! The shell-out bridge's process behaviour: the child leads its own group, and
//! a cancelled turn kills the whole group.
//!
//! Both tests drive a real child, so they run only under the integration
//! feature. They mirror `test/tools/handler/nu_cancel.rs`, which pins the same
//! guarantee for the `nu` builtin tool.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use nu_protocol::{ShellError, Signals};

use crate::plugin::HostServices;
use crate::plugin::engine::EmbeddedEngine;
use crate::plugin::engine::{EngineError, EvalClass};
use crate::plugin::host::HostLog;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A killed group vanishes in sub-millisecond time; one second is the ceiling
/// the acceptance criteria allow.
const KILL_WINDOW: Duration = Duration::from_secs(1);
/// Upper bound on waiting for the spawned command to publish its child pid.
const PID_FILE_WINDOW: Duration = Duration::from_secs(10);
/// Upper bound on a cancelled eval returning.
const EVAL_WINDOW: Duration = Duration::from_secs(10);

// region:    --- Tests

/// The shell the bridge starts leads a process group of its own, so a later kill
/// can reach every process the command spawned.
#[tokio::test]
async fn test_plugin_host_exec_child_leads_its_own_process_group() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    let report = temp.path().join("process-group.txt");
    let script = format!("exec \"ps -o pid= -o pgid= -p $$ > {}\"", report.display());

    // -- Exec
    engine.eval_script(&script).await?;
    let published = std::fs::read_to_string(&report)?;
    let numbers = published
        .split_whitespace()
        .filter_map(|number| number.parse::<i32>().ok())
        .collect::<Vec<_>>();

    // -- Check
    assert_eq!(
        numbers.len(),
        2,
        "the command must report its pid and its group; got {published:?}"
    );
    assert_eq!(
        numbers[0], numbers[1],
        "the child must lead its own process group, not the agent's; got {published:?}"
    );
    Ok(())
}

/// A cancelled turn kills the child's whole process group: the command's own
/// background child is gone too, and no rogue process survives the turn.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_plugin_host_exec_cancel_kills_the_process_group() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pid_file = temp.path().join("child.pid");
    let flag = Arc::new(AtomicBool::new(false));
    let engine = EmbeddedEngine::with_log_sink(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
        HostLog,
        None,
    )?;
    let script = format!(
        "exec \"sh -c 'sleep 30 & echo $! > {}; wait'\"",
        pid_file.display()
    );
    let eval = tokio::spawn(async move { engine.eval_script(&script).await });

    // -- Exec
    let child = wait_for_pid(&pid_file).await?;
    flag.store(true, Ordering::Relaxed);
    let end = tokio::time::timeout(EVAL_WINDOW, eval)
        .await
        .map_err(|_| "a cancelled exec must return")??;

    // -- Check
    exits_within(child, KILL_WINDOW).await?;
    match end {
        Err(EngineError::Eval(error)) if matches!(*error, ShellError::Interrupted { .. }) => Ok(()),
        other => Err(format!("a cancelled exec must answer Interrupted: {other:?}").into()),
    }
}

/// The `shell-out.nu` fixture's declared tool runs its body through the host
/// `exec` Decl, and a cancel during that call kills the tree the body spawned.
///
/// This is the journey's shell-out scenario minus the runtime: the script is the
/// real fixture, the tool is called by name with the model's JSON arguments, and
/// the kill is the session's own flag.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_plugin_host_exec_serves_the_shell_out_fixture() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pid_file = temp.path().join("fixture-child.pid");
    let flag = Arc::new(AtomicBool::new(false));
    let engine = EmbeddedEngine::with_log_sink(
        temp.path(),
        Signals::new(Arc::clone(&flag)),
        HostServices::default(),
        HostLog,
        None,
    )?;
    engine.eval_script(&shell_out_script()?).await?;
    let call = engine.clone();
    let arguments = serde_json::json!({ "pid_file": pid_file.display().to_string() });
    let eval = tokio::spawn(async move {
        call.eval_command("spawn-tree", arguments, EvalClass::Tool)
            .await
    });

    // -- Exec
    let child = wait_for_pid(&pid_file).await?;
    flag.store(true, Ordering::Relaxed);
    let end = tokio::time::timeout(EVAL_WINDOW, eval)
        .await
        .map_err(|_| "a cancelled tool call must return")??;

    // -- Check
    exits_within(child, KILL_WINDOW).await?;
    match end {
        Err(EngineError::Eval(error)) if matches!(*error, ShellError::Interrupted { .. }) => Ok(()),
        other => Err(format!("a cancelled tool call must answer Interrupted: {other:?}").into()),
    }
}

// endregion: --- Tests

/// The wall clock bounds a call that never finishes: the Decl kills the group
/// and reports the expiry instead of waiting for the command.
#[tokio::test]
async fn test_plugin_host_exec_enforces_the_wall_clock() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;
    let started = Instant::now();

    // -- Exec
    let end = engine.eval_script("exec 'sleep 30' --timeout 1").await;
    let elapsed = started.elapsed();

    // -- Check
    assert!(
        elapsed < EVAL_WINDOW,
        "the call must end with its wall clock; it took {} ms",
        elapsed.as_millis()
    );
    match end {
        Err(EngineError::Eval(error)) => match *error {
            ShellError::Generic(reason)
                if reason.msg.contains("did not finish within 1 seconds") =>
            {
                Ok(())
            }
            other => Err(format!("an expired call must name its deadline: {other:?}").into()),
        },
        other => Err(format!("an expired call must fail: {other:?}").into()),
    }
}

// region:    --- Test Support

/// The sheller plugin's fixture: one declared tool whose body shells out.
fn shell_out_script() -> Result<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/plugin/fixtures/plugins/shell-out/sheller/mod.nu");
    Ok(std::fs::read_to_string(path)?)
}

/// Poll the pid file the command writes. The file exists only once the child is
/// running, so it is a broadcast-free sync point.
async fn wait_for_pid(pid_file: &Path) -> Result<i32> {
    let deadline = Instant::now() + PID_FILE_WINDOW;
    loop {
        let published = tokio::fs::read_to_string(pid_file).await.ok();
        if let Some(pid) = published.and_then(|text| text.trim().parse::<i32>().ok()) {
            return Ok(pid);
        }
        if Instant::now() >= deadline {
            return Err("the command must publish its child pid".into());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Assert the pid dies inside `window`.
async fn exits_within(pid: i32, window: Duration) -> Result<()> {
    let deadline = Instant::now() + window;
    loop {
        if !is_alive(pid) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("pid {pid} must exit within {} ms", window.as_millis()).into());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn is_alive(pid: i32) -> bool {
    // SAFETY: signal 0 performs the permission and existence check only.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

// endregion: --- Test Support

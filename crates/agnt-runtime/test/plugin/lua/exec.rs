//! The `exec` bridge's process behaviour: the child leads its own group, and a
//! cancelled turn kills the whole group.
//!
//! Both tests drive a real child, so they run only under the integration
//! feature. They mirror `test/plugin/host/exec.rs`, which pins the same
//! guarantees for the Nushell Decl.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::plugin::engine::{EngineError, EvalClass, ToolGate};
use crate::plugin::host::HostServices;
use crate::plugin::lua::LuaEngine;

use super::support::{self, Result, declared, engine, write_script};

// region:    --- Constants

/// A killed group vanishes in sub-millisecond time; one second is the ceiling
/// the acceptance criteria allow.
const KILL_WINDOW: Duration = Duration::from_secs(1);
/// Upper bound on waiting for the spawned command to publish its child pid.
const PID_FILE_WINDOW: Duration = Duration::from_secs(10);
/// Upper bound on a cancelled eval returning.
const EVAL_WINDOW: Duration = Duration::from_secs(10);

// endregion: --- Constants

// region:    --- Fixtures

/// A plugin whose tool reports its pid and its process group.
const GROUP_SCRIPT: &str = r#"
function probe(report)
    return exec("ps -o pid= -o pgid= -p $$ > " .. report)
end
"#;

/// A plugin whose tool leaves a `sleep` in the background and records its pid,
/// so a cancelled turn must kill the whole process group for the pid to die.
const TREE_SCRIPT: &str = r#"
function spawn_tree(pid_file)
    return exec("sh -c 'sleep 30 & echo $! > " .. pid_file .. "; wait'")
end
"#;

// endregion: --- Fixtures

// region:    --- Tests

/// The shell the bridge starts leads a process group of its own, so a later kill
/// can reach every process the command spawned.
#[tokio::test]
async fn test_plugin_lua_exec_child_leads_its_own_process_group() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "grouper", &support::script("grouper", GROUP_SCRIPT))?;
    let engine = declared(engine(temp.path())?, &script)?;
    let report = temp.path().join("process-group.txt");

    // -- Exec
    engine
        .eval_command(
            "probe",
            json!({ "report": report.display().to_string() }),
            EvalClass::Tool,
        )
        .await?;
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
async fn test_plugin_lua_exec_cancel_kills_the_process_group() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let pid_file = temp.path().join("child.pid");
    let gate = ToolGate::new();
    let script = write_script(&temp, "tree", &support::script("tree", TREE_SCRIPT))?;
    let engine = LuaEngine::new_gated(temp.path(), HostServices::default(), gate.clone())?;
    let engine = declared(engine, &script)?;
    let call = engine.clone();
    let arguments = json!({ "pid_file": pid_file.display().to_string() });
    let eval = tokio::spawn(async move {
        call.eval_command("spawn_tree", arguments, EvalClass::Tool)
            .await
    });

    // -- Exec
    let child = wait_for_pid(&pid_file).await?;
    gate.interrupt().store(true, Ordering::Relaxed);
    let end = tokio::time::timeout(EVAL_WINDOW, eval)
        .await
        .map_err(|_| "a cancelled exec must return")??;

    // -- Check
    exits_within(child, KILL_WINDOW).await?;
    match end {
        Err(EngineError::Lua(message)) if message.contains("interrupted") => Ok(()),
        other => {
            Err(format!("a cancelled exec must answer the interrupted failure: {other:?}").into())
        }
    }
}

// endregion: --- Tests

// region:    --- Support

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

// endregion: --- Support

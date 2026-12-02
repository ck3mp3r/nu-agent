//! The plugin journey: config → manifest → engine → loader → registration →
//! tool execution → on_prompt → lifecycle, end to end.
//!
//! Every scenario loads a real fixture config through the real plugin host and
//! drives a real `AgentConversationRuntime` with a scripted model. A green
//! journey means the whole chain works, not one layer of it.

use std::path::Path;
use std::time::{Duration, Instant};

use nu_protocol::Span;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::Result;
use super::fixtures;
use super::harness::*;
use crate::bus::CancelEvent;
use crate::conversation::turn::TurnEnd;
use crate::protocol::contracts::CoreRuntime;
use crate::types::Message;
use crate::utils::value_ext::extract_response_text_from_value;

/// A killed group vanishes in sub-millisecond time; one second is the ceiling
/// the acceptance criteria allow.
const KILL_WINDOW: Duration = Duration::from_secs(1);
/// Upper bound on waiting for the spawned command to publish its child pid.
const PID_FILE_WINDOW: Duration = Duration::from_secs(10);
/// Upper bound on a cancelled turn returning.
const TURN_WINDOW: Duration = Duration::from_secs(10);
/// Upper bound on waiting for a plugin handler to write its journal.
const SIGNAL_WINDOW: Duration = Duration::from_secs(5);

// region:    --- Registration and tool execution

/// The declared tools reach the rig tool server the turn dispatches on.
#[tokio::test]
async fn test_plugin_journey_declared_tools_appear_in_the_tool_server() -> Result<()> {
    // -- Setup & Fixtures
    let harness = PluginHarness::build("tools", text_model("done")).await?;

    // -- Exec
    let names = harness.tool_names();

    // -- Check
    for expected in ["greet", "add"] {
        assert!(
            names.iter().any(|name| name == expected),
            "the tool server must hold '{expected}'; got {names:?}"
        );
    }
    Ok(())
}

/// A plugin tool evaluates nushell and returns the value the script computes.
#[tokio::test]
async fn test_plugin_journey_tool_returns_the_script_value() -> Result<()> {
    // -- Setup & Fixtures
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call("tc1", "greet", serde_json::json!({ "name": "Ada" })),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("greeted Ada".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let mut harness = PluginHarness::build("tools", model).await?;

    // -- Exec
    expect_completed(
        harness
            .runtime
            .execute_turn("greet Ada".to_string(), None, Span::test_data(), None)
            .await,
    )?;

    // -- Check
    let messages = harness.conversation().await?;
    let result = tool_result_text(&messages, "tc1")
        .ok_or("the turn must persist the plugin tool's result")?;
    assert!(
        result.contains("hello, Ada"),
        "the tool must return the value the script computes; got: {result}"
    );
    Ok(())
}

/// The broken plugin is skipped and the healthy plugin beside it still loads.
#[tokio::test]
async fn test_plugin_journey_broken_plugin_is_skipped() -> Result<()> {
    // -- Setup & Fixtures
    let harness = PluginHarness::build("broken-alongside", text_model("done")).await?;

    // -- Exec
    let names = harness.tool_names();

    // -- Check
    assert!(
        names.iter().any(|name| name == "greet"),
        "the healthy plugin must still load; got {names:?}"
    );
    assert!(
        !names.iter().any(|name| name == "broken_tool"),
        "the plugin that cannot parse must be skipped; got {names:?}"
    );
    Ok(())
}

// endregion: --- Registration and tool execution

// region:    --- on_prompt

/// The on_prompt handler runs before the model call, and its augmentation rides
/// the turn: the user message's leading part, never the system block.
#[tokio::test]
async fn test_plugin_journey_on_prompt_augments_the_prompt() -> Result<()> {
    // -- Setup & Fixtures
    let mut harness = PluginHarness::build("on-prompt", text_model("noted")).await?;

    // -- Exec
    expect_completed(
        harness
            .runtime
            .execute_turn(
                "remember the milk".to_string(),
                None,
                Span::test_data(),
                None,
            )
            .await,
    )?;

    // -- Check
    let requests = harness.requests();
    let request = requests.first().ok_or("the model must be called")?;
    let system = system_text(request).ok_or("the model must be sent a system prompt")?;
    assert!(
        !system.contains("RECALL"),
        "the augmentation must ride the turn, not the system block; got: {system}"
    );
    assert_eq!(
        prompt_parts(request),
        vec![
            "RECALL[remember the milk]: the user prefers tea".to_string(),
            "remember the milk".to_string(),
        ],
        "the augmentation is the user message's leading part, the prompt the part after it"
    );
    Ok(())
}

/// A failing on_prompt handler is skipped: the turn continues with the prompt
/// unchanged.
#[tokio::test]
async fn test_plugin_journey_failing_on_prompt_leaves_the_prompt_unchanged() -> Result<()> {
    // -- Setup & Fixtures
    let mut harness =
        PluginHarness::build("on-prompt-fail-open", text_model("still answered")).await?;

    // -- Exec
    let value = expect_completed(
        harness
            .runtime
            .execute_turn(
                "remember the milk".to_string(),
                None,
                Span::test_data(),
                None,
            )
            .await,
    )?;

    // -- Check
    assert_eq!(
        extract_response_text_from_value(&value),
        "still answered",
        "a failing on_prompt handler must not stop the turn"
    );
    let requests = harness.requests();
    let request = requests.first().ok_or("the model must be called")?;
    assert_eq!(
        prompt_parts(request),
        vec!["remember the milk".to_string()],
        "the turn's user message carries the prompt alone when no handler answered"
    );
    Ok(())
}

/// The composed augmentation is budget-capped: once the flood handler fills the
/// budget, a later handler is never invoked.
///
/// The budget is the one the fixture config declares, never the built-in
/// default: the flood is cut at the configured value, so its own end marker
/// never reaches the prompt.
#[tokio::test]
async fn test_plugin_journey_on_prompt_stops_at_the_budget() -> Result<()> {
    // -- Setup & Fixtures
    let budget = fixtures::declared_budget(&fixtures::config("on-prompt-budget"))?;
    let mut harness = PluginHarness::build("on-prompt-budget", text_model("noted")).await?;

    // -- Exec
    expect_completed(
        harness
            .runtime
            .execute_turn(
                "remember the milk".to_string(),
                None,
                Span::test_data(),
                None,
            )
            .await,
    )?;

    // -- Check
    let requests = harness.requests();
    let request = requests.first().ok_or("the model must be called")?;
    let turn_text = prompt_parts(request).join("\n");
    assert!(
        turn_text.contains("HUGE-START"),
        "the flood's admitted prefix must reach the turn"
    );
    assert!(
        !turn_text.contains("HUGE-END"),
        "the flood must be cut at the configured {budget}-token budget, not composed whole"
    );
    assert!(
        !turn_text.contains("LATE"),
        "the handler declared after the budget was exhausted must not run"
    );
    Ok(())
}

// endregion: --- on_prompt

// region:    --- Lifecycle

/// The lifecycle handlers run in-process: agent start writes its marker while
/// the plugins load, and turn complete lands its durable write during the turn.
///
/// The handler's own journal is the sync point, so the assertion cannot race the
/// turn's settlement.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_plugin_journey_lifecycle_handlers_write_their_journal() -> Result<()> {
    // -- Setup & Fixtures
    let harness = PluginHarness::build("lifecycle", text_model("noted")).await?;
    let root = harness.root().to_path_buf();
    let started = wait_for_signal(&root.join("agent-start.txt")).await?;

    // -- Exec
    // The handler's own journal is the sync point: the turn's settlement order
    // cannot race the assertion.
    let PluginHarness {
        mut runtime,
        temp_dir,
        ..
    } = harness;
    let turn = tokio::spawn(async move {
        runtime
            .execute_turn(
                "remember the milk".to_string(),
                None,
                Span::test_data(),
                None,
            )
            .await
    });
    let completed = wait_for_signal(&root.join("turn-complete.txt")).await?;
    let end = tokio::time::timeout(TURN_WINDOW, turn)
        .await
        .map_err(|_| "the turn must return")??;

    // -- Check
    assert_eq!(
        started, "started",
        "the agent-start handler must run when the host loads the plugins"
    );
    expect_completed(end)?;
    assert_eq!(
        completed, "remember the milk",
        "the turn-complete write must land, not be fire-and-forget"
    );
    drop(temp_dir);
    Ok(())
}

/// A plugin that declares only on_agent_stopped runs its handler when the surface
/// ends the session: no turn is needed to drive it.
#[tokio::test]
async fn test_plugin_journey_agent_stop_runs_on_shutdown() -> Result<()> {
    // -- Setup & Fixtures
    let mut harness = PluginHarness::build("agent-stop", text_model("noted")).await?;

    // -- Exec
    harness.shutdown().await?;

    // -- Check
    let stopped = std::fs::read_to_string(harness.root().join("agent-stop.txt"))?;
    assert_eq!(
        stopped, "stopped",
        "the agent-stop handler must run on shutdown, not be skipped"
    );
    Ok(())
}

/// A failing turn-complete handler is logged, and the turn completes anyway.
#[tokio::test]
async fn test_plugin_journey_failing_turn_complete_does_not_fail_the_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut harness = PluginHarness::build("lifecycle-failing", text_model("noted")).await?;

    // -- Exec
    let end = harness
        .runtime
        .execute_turn(
            "remember the milk".to_string(),
            None,
            Span::test_data(),
            None,
        )
        .await;

    // -- Check
    assert!(
        matches!(end, TurnEnd::Completed { .. }),
        "a failing observe-only handler must not fail the turn; got {end:?}"
    );
    Ok(())
}

// endregion: --- Lifecycle

// region:    --- Shell-out

/// A tool that shells out through the host `run` Decl is killed as a process
/// group when the turn cancels: no rogue process survives.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_plugin_journey_cancel_kills_the_run_child() -> Result<()> {
    // -- Setup & Fixtures
    let pid_dir = tempfile::tempdir()?;
    let pid_file = pid_dir.path().join("child.pid");
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call(
                "tc1",
                "spawn-tree",
                serde_json::json!({ "pid_file": pid_file.display().to_string() }),
            ),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("unreachable".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let harness = PluginHarness::build("shell-out", model).await?;
    let PluginHarness {
        mut runtime,
        bus,
        temp_dir,
        ..
    } = harness;

    // -- Exec
    let turn = tokio::spawn(async move {
        runtime
            .execute_turn("spawn the tree".to_string(), None, Span::test_data(), None)
            .await
    });
    let child_pid = wait_for_child_pid(&pid_file).await?;
    cancel_when_subscribed(&bus).await;
    let end = tokio::time::timeout(TURN_WINDOW, turn)
        .await
        .map_err(|_| "a cancelled turn must return")??;

    // -- Check
    exits_within(child_pid, KILL_WINDOW).await?;
    assert!(
        matches!(end, TurnEnd::Cancelled { .. }),
        "a cancelled turn must settle as cancelled; got {end:?}"
    );
    drop(temp_dir);
    Ok(())
}

// endregion: --- Shell-out

// region:    --- Support

/// The response value a completed turn reports.
fn expect_completed(end: TurnEnd) -> Result<nu_protocol::Value> {
    match end {
        TurnEnd::Completed { value } => Ok(value),
        TurnEnd::Failed(failure) => {
            Err(format!("the turn should complete: {}", failure.error).into())
        }
        TurnEnd::Cancelled { .. } => Err("the turn should complete; it was cancelled".into()),
    }
}

/// The persisted content of the tool result for `call_id`, when the turn
/// persisted one.
fn tool_result_text(messages: &[Message], call_id: &str) -> Option<String> {
    messages.iter().find_map(|message| {
        let Message::User { content } = message else {
            return None;
        };
        content.iter().find_map(|content| {
            let rig::message::UserContent::ToolResult(result) = content else {
                return None;
            };
            (result.call.wire().as_ref() == call_id).then(|| format!("{:?}", result.content))
        })
    })
}

/// The content of the journal file at `path`, once a plugin handler has written
/// it.
///
/// A handler signals through the world it touches, so its journal is the sync
/// point a test can wait on: waiting on it cannot race a turn's settlement.
async fn wait_for_signal(path: &Path) -> Result<String> {
    let deadline = Instant::now() + SIGNAL_WINDOW;
    loop {
        let published = tokio::fs::read_to_string(path).await.ok();
        if let Some(content) = published.filter(|content| !content.is_empty()) {
            return Ok(content);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "the plugin handler must write its journal at {}",
                path.display()
            )
            .into());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Poll the pid file the command writes. A broadcast-free sync point: the file
/// exists only once the grandchild is running.
async fn wait_for_child_pid(pid_file: &Path) -> Result<i32> {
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

/// Publish the cancel once the turn subscribed to the channel: a broadcast
/// send succeeds only when a receiver is live. Bounded so a missed
/// subscription cannot hang the test.
async fn cancel_when_subscribed(bus: &crate::bus::Bus) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if bus.cancel().send(CancelEvent::Requested).await.is_ok() {
            return;
        }
        if Instant::now() >= deadline {
            return;
        }
        tokio::task::yield_now().await;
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

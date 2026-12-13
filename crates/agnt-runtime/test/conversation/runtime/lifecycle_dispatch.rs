//! The plugin lifecycle observation at a settled turn.
//!
//! One rule for every leg: a handler observes, so a handler that fails changes
//! nothing. A completed turn stays completed, and a turn that settled failed or
//! cancelled keeps the classification that ended it. The failure reaches the log
//! and the observation reached the plugin.
//!
//! The handler is the production one — a script evaluated on the session's own
//! engine — so the failure travels the path a real journal write travels.

// region:    --- Modules

use std::path::{Path, PathBuf};
use std::time::Duration;

use nu_protocol::Span;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::harness::*;
use super::*;
use crate::conversation::state::permission::PermissionState;
use crate::conversation::turn::TurnEnd;
use crate::protocol::contracts::CoreRuntime;
use crate::tools::authz::{PermissionsConfig, SessionGrantCache, ToolVisibility};
use crate::tools::handler::McpToolRegistry;
use crate::types::ToolAnnotations;

// endregion: --- Modules

// region:    --- Fixtures

/// The failure every handler in this module answers with.
const WRITE_FAILURE: &str = "the journal could not record";

/// The plugin whose turn-complete handler always fails.
const FAILING_PLUGIN: &str = "failing-journal";

/// The fragment every failed-observation log line carries.
const LOG_FRAGMENT: &str = "a plugin lifecycle handler did not answer";

/// How long a test waits for an observation the observer task delivers.
const OBSERVATION_WAIT: Duration = Duration::from_secs(2);

/// Install a turn-complete handler that records its observation, then fails.
///
/// The handler is a plugin directory the session's own host discovers, as a user's
/// is. The marker file is the proof the observation arrived; the error is the
/// failure the session must survive. Answers the marker path.
async fn install_failing_journal(fixture: &mut RuntimeFixture) -> Result<PathBuf> {
    let root = fixture.root().to_path_buf();
    let plugins = root.join("plugins");
    let module = plugins.join(FAILING_PLUGIN);
    std::fs::create_dir_all(&module)?;
    let marker = root.join("turn-complete.txt");
    std::fs::write(
        module.join("mod.nu"),
        format!(
            "def plugin_manifest [] {{ {{ name: '{FAILING_PLUGIN}', version: '0.0.1', capabilities: ['on_turn_completed'], tools: [] }} }}\n\
             def on_turn_completed [context] {{ '{WRITE_FAILURE}' | save --force '{}' ; error make {{ msg: '{WRITE_FAILURE}' }} }}\n",
            marker.display()
        ),
    )?;
    let agent_context = fixture.runtime.agent_context().clone();
    fixture
        .runtime
        .plugin_host
        .load(&plugins, agent_context)
        .await;
    Ok(marker)
}

/// Wait for `path` to appear: the observation is delivered by the observer task,
/// which the turn does not await.
async fn wait_for(path: &Path) -> Result<()> {
    let deadline = tokio::time::Instant::now() + OBSERVATION_WAIT;
    while tokio::time::Instant::now() < deadline {
        if path.exists() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Err(format!("{} was never written", path.display()).into())
}

/// Wait for a captured log line carrying both `fragment` and `plugin`.
///
/// The marker is written inside the handler's own evaluation, so it appears
/// before the evaluation's error has travelled back to the dispatch that logs
/// it. The record is also captured per thread, so the wait yields until the
/// observer task has emitted it on this thread.
async fn wait_for_log(fragment: &str, plugin: &str) -> Result<()> {
    let deadline = tokio::time::Instant::now() + OBSERVATION_WAIT;
    let mut logged = captured(fragment);
    while !logged.iter().any(|body| body.contains(plugin)) {
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "no captured log line carried `{fragment}` and `{plugin}` within the {OBSERVATION_WAIT:?} deadline; got: {logged:?}"
            )
            .into());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        logged = captured(fragment);
    }
    Ok(())
}

/// The process's records whose message contains `fragment`, drained as read.
fn captured(fragment: &str) -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .map(|log| log.body.clone())
            .filter(|body| body.contains(fragment))
            .collect();
    });
    found.into_inner()
}

/// A permission policy that allows everything, so the cancelling tool is not
/// waiting on a prompt.
///
/// The policy is written the way a user writes it — `"*" = "allow"` in the
/// `[permissions]` table — so the resolver is built by its production path.
fn allow_all_permissions() -> PermissionsConfig {
    let plugin_config = crate::config::PluginConfig {
        permissions: Some(toml::Value::Table(toml::map::Map::from_iter([(
            "*".to_string(),
            toml::Value::String("allow".to_string()),
        )]))),
        ..crate::config::PluginConfig::default()
    };
    PermissionsConfig::from_plugin_config(&plugin_config, true, ToolVisibility::DenyExcluded)
}

/// The definition the model's tool call resolves against.
fn cancel_tool_definition() -> Result<ToolDefinition> {
    Ok(ToolDefinition {
        annotations: ToolAnnotations::default(),
        name: ToolName::new("test_cancel_tool")?,
        description: "Cancels the turn.".to_string(),
        parameters: serde_json::json!({ "type": "object", "properties": {} }),
    })
}

/// A tool that publishes the session's cancel from inside its own call, so the
/// turn settles cancelled without a race against the model stream.
struct CancellingTool {
    bus: crate::bus::Bus,
}

impl rig::tool::Tool for CancellingTool {
    const NAME: &'static str = "test_cancel_tool";
    type Error = std::convert::Infallible;
    type Args = serde_json::Value;
    type Output = String;

    fn description(&self) -> String {
        "Cancels the turn.".to_string()
    }

    fn parameters(&self) -> serde_json::Value {
        serde_json::json!({ "type": "object", "properties": {} })
    }

    async fn call(
        &self,
        _context: &mut rig::tool::ToolContext,
        _args: Self::Args,
    ) -> core::result::Result<Self::Output, Self::Error> {
        let _ = self
            .bus
            .cancel()
            .send(crate::bus::CancelEvent::Requested)
            .await;
        Ok("cancelling_tool_result".to_string())
    }
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a turn settles Completed and its TurnComplete handler fails, THE turn
/// SHALL stay Completed, SHALL deliver the observation to the handler, and SHALL
/// log the failure.
#[tokio::test]
async fn completed_turn_survives_a_failing_lifecycle_handler() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let mut fixture = make_runtime(text_model("the answer"))?;
    let marker = install_failing_journal(&mut fixture).await?;

    // -- Exec
    let end = fixture
        .runtime
        .execute_turn("hi".to_string(), None, Span::test_data(), None)
        .await;

    // -- Check
    let TurnEnd::Completed { .. } = end else {
        return Err(format!("a failed handler must not fail a completed turn; got {end:?}").into());
    };
    wait_for(&marker).await?;
    wait_for_log(LOG_FRAGMENT, FAILING_PLUGIN).await?;
    Ok(())
}

/// WHEN a turn settles Failed on a model error and its TurnComplete handler
/// fails, THE turn SHALL keep the model failure as its cause.
#[tokio::test]
async fn failed_turn_keeps_the_model_failure() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let model = MockCompletionModel::from_stream_turns([vec![MockStreamEvent::error(
        "500 api_error internal server error",
    )]]);
    let mut fixture = make_runtime(model)?;
    install_failing_journal(&mut fixture).await?;

    // -- Exec
    let end = fixture
        .runtime
        .execute_turn("hi".to_string(), None, Span::test_data(), None)
        .await;

    // -- Check
    let TurnEnd::Failed(failure) = end else {
        return Err(format!("a model failure must settle the turn failed; got {end:?}").into());
    };
    assert!(
        failure.error.to_string().contains("Turn failed"),
        "the turn's cause must stay the model failure; got: {}",
        failure.error
    );
    assert!(
        !failure.error.msg.contains("plugin lifecycle handler"),
        "the observed failure must not replace the model failure; got: {}",
        failure.error.msg
    );
    Ok(())
}

/// WHEN a turn settles Cancelled and its TurnComplete handler fails, THE turn
/// SHALL keep the cancelled classification and its value.
#[tokio::test]
async fn cancelled_turn_keeps_its_classification() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call("tc1", "test_cancel_tool", serde_json::json!({})),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("unreachable".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let mut fixture = make_runtime_with_mcp(
        model,
        McpToolRegistry::empty(),
        vec![cancel_tool_definition()?],
    )?;
    fixture.runtime.tool_server_handle.add_tool(CancellingTool {
        bus: fixture.runtime.bus.clone(),
    });
    let permissions = allow_all_permissions();
    fixture.runtime.permission_state = PermissionState::new(
        permissions.clone(),
        permissions,
        None,
        SessionGrantCache::default(),
        "test permissions summary".to_string(),
    );
    install_failing_journal(&mut fixture).await?;

    // -- Exec
    let end = fixture
        .runtime
        .execute_turn("cancel me".to_string(), None, Span::test_data(), None)
        .await;

    // -- Check: the cancelled turn keeps its classification and the response
    // record it settled with, not a placeholder.
    let TurnEnd::Cancelled { value } = end else {
        return Err(format!("a cancelled turn must settle cancelled; got {end:?}").into());
    };
    let record = value
        .as_record()
        .map_err(|error| format!("a cancelled turn keeps its response record: {error}"))?;
    let meta = record
        .get("_meta")
        .and_then(|meta| meta.as_record().ok())
        .ok_or("the settled response carries its _meta record")?;
    assert_eq!(
        meta.get("session_id").and_then(|id| id.as_str().ok()),
        Some("test-session"),
        "the cancelled turn keeps the response it settled with"
    );
    Ok(())
}

// endregion: --- Tests

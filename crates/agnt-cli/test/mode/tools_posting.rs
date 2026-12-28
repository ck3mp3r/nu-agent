//! The `/tools` posting: the mode reads the active persona's tool catalog at every
//! panel open and posts the rows fresh, never a cached copy.

use std::path::{Path, PathBuf};

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_runtime::agent_context::AgentContext;
use agnt_runtime::bus::{AgentTx, Bus, FactRecord};
use agnt_runtime::config::{Paths, PluginConfig};
use agnt_runtime::conversation::contracts::{PluginSession, RuntimeAccess};
use agnt_runtime::conversation::turn::TurnEnd;
use agnt_runtime::plugin::{DisplayContext, PluginLoadTarget, PreviewRefresher, SessionObserver};
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::protocol::persona::PersonaSummary;
use agnt_runtime::protocol::{McpManagement, ToolPermissionSnapshot};
use agnt_runtime::session::management::{SessionPersistence, SessionState};
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;
use agnt_tty::LoopPosting;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use serde_json::Value;

use crate::mode::tty::TtyModeOptions;
use crate::mode::tty_loop::command::serve_command;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Types

/// A runtime whose tool catalog the test sets, so two consecutive `/tools` opens read
/// two different snapshots. It lives here because the shared support double answers the
/// empty default and is private to its own module tree.
struct SnapshotRuntime {
    rows: Vec<ToolPermissionRow>,
    paths: Paths,
    bus: Bus,
    agent_context: AgentContext,
}

// endregion: --- Types

// region:    --- Fixtures

/// A runtime whose snapshot is `rows`.
fn runtime_with(rows: Vec<ToolPermissionRow>) -> SnapshotRuntime {
    SnapshotRuntime {
        rows,
        paths: test_paths(),
        bus: Bus::default(),
        agent_context: AgentContext::default(),
    }
}

/// One tool row as the snapshot delivered it.
fn row(name: &str, action: ToolPermissionAction, visible: bool) -> ToolPermissionRow {
    ToolPermissionRow {
        name: name.to_string(),
        action,
        visible,
    }
}

/// The surface a mode paints at, without a terminal: no escape, full content.
fn options() -> TtyModeOptions {
    TtyModeOptions {
        ui_policy: UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        is_terminal: false,
        theme_name: agnt_render::ThemeName::default(),
    }
}

/// The postings one submission answered with.
async fn served(runtime: &mut SnapshotRuntime, text: &str) -> Result<Vec<LoopPosting>> {
    let (tx, rx) = std::sync::mpsc::channel::<LoopPosting>();
    serve_command(runtime, &options(), text, &tx).await;
    drop(tx);
    let mut postings = Vec::new();
    while let Ok(posting) = rx.try_recv() {
        postings.push(posting);
    }
    Ok(postings)
}

/// Every application path, rooted at a directory no test writes to.
fn test_paths() -> Paths {
    let dir = PathBuf::from("/tmp/agnt-cli-tools-posting-test");
    Paths {
        config_path: dir.join("config.toml"),
        dotenv_path: dir.join(".env"),
        agents_dir: dir.join("agents"),
        copilot_token_dir: dir.join("copilot"),
        store_path: dir.join("store.json"),
        log_dir: dir.join("log"),
        audit_log_path: dir.join("audit.log"),
        secrets_path: dir.join("secrets"),
        models_cache_path: dir.join("models.json"),
        theme_path: dir.join("theme"),
        grammar_cache_dir: dir.join("grammar"),
    }
}

// endregion: --- Fixtures

// region:    --- Trait Implementations

impl CoreRuntime for SnapshotRuntime {
    async fn execute_turn(
        &mut self,
        _prompt: String,
        _context: Option<String>,
        _task_id: Option<String>,
    ) -> TurnEnd {
        TurnEnd::Completed { value: Value::Null }
    }
}

impl RuntimeAccess for SnapshotRuntime {
    fn paths(&self) -> &Paths {
        &self.paths
    }

    fn agent_context(&self) -> &AgentContext {
        &self.agent_context
    }

    fn bus_handle(&self) -> Bus {
        self.bus.clone()
    }

    fn provider_name(&self) -> &str {
        "test"
    }

    fn model(&self) -> &str {
        "test/model"
    }

    fn mcp_caller_cwd(&self) -> Option<&Path> {
        None
    }

    fn mcp_lifecycle_projection(&self) -> &[McpServerLifecycle] {
        &[]
    }

    fn available_agent_summaries(&self) -> &[PersonaSummary] {
        &[]
    }

    fn agent_identity(&self) -> Option<&str> {
        None
    }

    fn agent_icon(&self) -> Option<&str> {
        None
    }

    fn startup_plugin_config(&self) -> Option<&PluginConfig> {
        None
    }

    fn display_context(&self) -> DisplayContext {
        DisplayContext::default()
    }

    fn preview_refresher(&self) -> PreviewRefresher {
        PreviewRefresher::default()
    }

    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        tokio::spawn(future)
    }
}

impl SessionPersistence for SnapshotRuntime {}

impl ModelSwitching for SnapshotRuntime {
    async fn switch_model(
        &mut self,
        _model_spec: &str,
    ) -> core::result::Result<(String, Option<u64>), String> {
        Err("this session switches no model".to_string())
    }

    async fn switch_agent(&mut self, _agent_name: &str) -> core::result::Result<String, String> {
        Err("this session switches no agent".to_string())
    }

    fn active_model_identity(&self) -> String {
        "test/model".to_string()
    }

    fn max_context_tokens(&self) -> Option<u64> {
        None
    }
}

impl McpManagement for SnapshotRuntime {}

impl SessionState for SnapshotRuntime {}

impl PluginLoadTarget for SnapshotRuntime {}

impl PluginSession for SnapshotRuntime {
    async fn load_plugins(&mut self) {}

    fn observe_agent_events(&self, _agent_tx: &AgentTx) -> Option<tokio::task::JoinHandle<()>> {
        None
    }

    fn observe_session_events(&mut self) -> Option<SessionObserver> {
        None
    }

    async fn shutdown_plugins(&mut self) {}

    fn plugin_summary(&self) -> Vec<FactRecord> {
        Vec::new()
    }
}

impl ToolPermissionSnapshot for SnapshotRuntime {
    fn tool_permission_snapshot(&self) -> Vec<ToolPermissionRow> {
        self.rows.clone()
    }
}

// endregion: --- Trait Implementations

/// WHEN `/tools` is confirmed twice across a snapshot change, THEN each open posts the
/// rows the runtime read at that open: the second open reflects the change, so no
/// cached posting survives the first press.
#[tokio::test]
async fn test_mode_tools_posting_snapshot_is_fresh_at_each_open() -> Result<()> {
    // -- Setup & Fixtures
    let before = vec![
        row("read", ToolPermissionAction::Allow, true),
        row("bash", ToolPermissionAction::Ask, true),
    ];
    let after = vec![
        row("read", ToolPermissionAction::Deny, false),
        row("write", ToolPermissionAction::Ask, true),
    ];
    let mut runtime = runtime_with(before.clone());

    // -- Exec
    let opened = served(&mut runtime, "/tools").await?;
    runtime.rows = after.clone();
    let reopened = served(&mut runtime, "/tools").await?;

    // -- Check
    assert_eq!(
        opened,
        vec![LoopPosting::ToolsBlock(before)],
        "the first open posts the snapshot as it read it"
    );
    assert_eq!(
        reopened,
        vec![LoopPosting::ToolsBlock(after)],
        "the second open posts the changed snapshot, not the first"
    );
    Ok(())
}

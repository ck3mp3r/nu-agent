//! Shared test doubles for the CLI mode tests.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use super::*;

use agnt_kernel::plugin::PluginCommand;
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::conversation::turn::TurnEnd;
use agnt_runtime::orchestrator::external::{
    ExternalCompletion, ExternalMessage, ExternalPart, ExternalRole, ExternalTask,
    ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::{
    CompactionRecord, CompactionSource, InferenceId, InferenceRecord, PromptRecord, PromptStamps,
    SessionId, SessionLifecycle, SessionRecord, ToolOutcome, ToolRecord, TurnRecord,
};
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};

use crate::mode::tty::TtyModeOptions;

// region:    --- Test Support

/// A spawned observer task that never finishes on its own: it waits for the
/// process-wide channel to close.
///
/// Stands in for a plugin observer the surface owns: the surface holds the
/// handle, not the work.
pub(super) fn hanging_observer() -> tokio::task::JoinHandle<()> {
    tokio::spawn(std::future::pending())
}

// endregion: --- Test Support

// region:    --- Fixtures

/// The lane a fixture record rides: the event lane's discrete records, or the
/// text lane's streamed deltas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Lane {
    Event,
    Text,
}

/// A buffer a mode paints into and the test reads back.
#[derive(Clone, Default)]
pub(super) struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl SharedBuffer {
    pub(super) fn text(&self) -> String {
        match self.0.lock() {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(_) => String::new(),
        }
    }
}

impl Write for SharedBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut bytes = self
            .0
            .lock()
            .map_err(|_| std::io::Error::other("the capture is poisoned"))?;
        bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A runtime that publishes one turn's records and answers a fixed value.
pub(super) struct TranscriptRuntime {
    pub(super) bus: agnt_runtime::bus::Bus,
    pub(super) paths: agnt_runtime::config::Paths,
    pub(super) agent_context: agnt_runtime::agent_context::AgentContext,
    pub(super) records: Vec<(Lane, SessionRecord)>,
    /// The rewrites the router dispatched into this double, in order.
    pub(super) rewrites: Vec<Rewrite>,
    /// The slash commands the session's plugins declared, keyed as the runtime
    /// keys them.
    pub(super) plugin_commands: BTreeMap<String, PluginCommand>,
    /// The plugin load summary the double's host reported, in load order.
    pub(super) plugin_summary: Vec<agnt_runtime::bus::FactRecord>,
    /// The MCP servers the double's runtime projects.
    pub(super) mcp_servers: Vec<agnt_runtime::tools::mcp::runtime::McpServerLifecycle>,
    /// The working directory the double reports, when it reports one.
    pub(super) caller_cwd: Option<std::path::PathBuf>,
    /// The reason the double's sweep gives for running nothing, when one is set:
    /// the availability gate's refusal, which is narrated and never persisted.
    pub(super) compaction_refusal: Option<String>,
    /// The warning the double narrates while its turn runs, when one is set: the
    /// narration a turn owes a surface's status line and never a transcript row.
    pub(super) turn_warning: Option<String>,
    /// The turn error the double's sweep narrates, when one is set: the narration a
    /// surface still paints a row for (:954).
    pub(super) compaction_error: Option<String>,
}

/// One rewrite a dispatch performed on this double.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rewrite {
    Compaction,
    Uncompaction,
    NewSession,
}

impl TranscriptRuntime {
    pub(super) fn new(records: Vec<(Lane, SessionRecord)>) -> Self {
        Self {
            bus: agnt_runtime::bus::Bus::default(),
            paths: test_paths(),
            agent_context: agnt_runtime::agent_context::AgentContext::default(),
            records,
            rewrites: Vec::new(),
            plugin_commands: BTreeMap::new(),
            plugin_summary: Vec::new(),
            mcp_servers: Vec::new(),
            caller_cwd: None,
            compaction_refusal: None,
            turn_warning: None,
            compaction_error: None,
        }
    }

    /// The registry the session's plugins declared.
    pub(super) fn with_plugin_command(mut self, command: PluginCommand) -> Self {
        self.plugin_commands.insert(command.name.clone(), command);
        self
    }

    /// The plugin load summary the double's host reported.
    pub(super) fn with_plugin_facts(mut self, facts: Vec<agnt_runtime::bus::FactRecord>) -> Self {
        self.plugin_summary = facts;
        self
    }

    /// The MCP servers the double's runtime projects.
    pub(super) fn with_mcp_servers(
        mut self,
        servers: Vec<agnt_runtime::tools::mcp::runtime::McpServerLifecycle>,
    ) -> Self {
        self.mcp_servers = servers;
        self
    }

    /// The working directory the double reports.
    pub(super) fn with_caller_cwd(mut self, cwd: impl Into<std::path::PathBuf>) -> Self {
        self.caller_cwd = Some(cwd.into());
        self
    }

    /// The reason the sweep states instead of running: the gate's refusal.
    pub(super) fn with_compaction_refusal(mut self, reason: impl Into<String>) -> Self {
        self.compaction_refusal = Some(reason.into());
        self
    }

    /// The warning the double narrates while its turn runs.
    pub(super) fn with_turn_warning(mut self, text: impl Into<String>) -> Self {
        self.turn_warning = Some(text.into());
        self
    }

    /// The turn error the double's sweep narrates.
    pub(super) fn with_compaction_error(mut self, text: impl Into<String>) -> Self {
        self.compaction_error = Some(text.into());
        self
    }

    /// Wait until the mode's drain holds the stream, then the rest of its lanes.
    ///
    /// The drain subscribes the text lane and the gate lane before the stream,
    /// so one subscriber on the stream means the whole lane set is live.
    async fn wait_for_drain(&self) {
        for _ in 0..1_000 {
            if self.bus.stream().subscriber_count() > 0 {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    }
}

impl CoreRuntime for TranscriptRuntime {
    async fn execute_turn(
        &mut self,
        prompt: String,
        _context: Option<String>,
        span: Span,
        _task_id: Option<String>,
    ) -> TurnEnd {
        self.wait_for_drain().await;
        // The warning a turn narrates is the narration a surface's status line marks:
        // it is published before any record, so a drain that reads only records never
        // sees it at all.
        if let Some(text) = &self.turn_warning {
            let _ = self.bus.narration().publish(
                agnt_runtime::protocol::events::NarrationEvent::SystemMessage {
                    kind: agnt_runtime::protocol::events::NoticeKind::Warning,
                    text: text.clone(),
                },
            );
        }
        // The prompt record is the run's own, so the frame a settle carries names
        // the prompt that produced it: a session's turns are told apart by the
        // rows they drew.
        let _ = self
            .bus
            .stream()
            .publish(SessionRecord::Prompt(PromptRecord {
                text: prompt.clone(),
                stamps: PromptStamps::default(),
                task_id: None,
            }));
        for (lane, record) in &self.records {
            let _ = match lane {
                Lane::Event => self.bus.stream().publish(record.clone()),
                Lane::Text => self.bus.stream().publish_text(record.clone()),
            };
        }
        TurnEnd::Completed {
            value: Value::string(prompt, span),
        }
    }
}

impl RuntimeAccess for TranscriptRuntime {
    fn paths(&self) -> &agnt_runtime::config::Paths {
        &self.paths
    }

    fn agent_context(&self) -> &agnt_runtime::agent_context::AgentContext {
        &self.agent_context
    }

    fn bus_handle(&self) -> agnt_runtime::bus::Bus {
        self.bus.clone()
    }

    fn provider_name(&self) -> &str {
        "test"
    }

    fn model(&self) -> &str {
        "test/model"
    }

    fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        self.caller_cwd.as_deref()
    }

    fn mcp_lifecycle_projection(&self) -> &[agnt_runtime::tools::mcp::runtime::McpServerLifecycle] {
        &self.mcp_servers
    }

    fn available_agent_summaries(&self) -> &[agnt_runtime::protocol::persona::PersonaSummary] {
        &[]
    }

    fn agent_identity(&self) -> Option<&str> {
        None
    }

    fn agent_icon(&self) -> Option<&str> {
        None
    }

    fn startup_plugin_config(&self) -> Option<&agnt_runtime::config::PluginConfig> {
        None
    }

    fn display_context(&self) -> agnt_runtime::plugin::DisplayContext {
        agnt_runtime::plugin::DisplayContext::default()
    }

    fn preview_refresher(&self) -> agnt_runtime::plugin::PreviewRefresher {
        agnt_runtime::plugin::PreviewRefresher::default()
    }

    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        tokio::spawn(future)
    }
}

impl SessionPersistence for TranscriptRuntime {
    /// The double runs the sweep the router dispatched and publishes its row, so
    /// the mode's own fold sees what a real sweep leaves. A gate that refuses the
    /// sweep narrates the reason and leaves the region untouched, exactly as the
    /// runtime's own gate does.
    async fn run_compaction(
        &mut self,
        source: CompactionSource,
    ) -> core::result::Result<(), String> {
        if let Some(reason) = self.compaction_refusal.clone() {
            let _ = self.bus.narration().publish(
                agnt_runtime::protocol::events::NarrationEvent::SystemMessage {
                    kind: agnt_runtime::protocol::events::NoticeKind::Warning,
                    text: reason,
                },
            );
            return Ok(());
        }
        if let Some(text) = self.compaction_error.clone() {
            let _ = self.bus.narration().publish(
                agnt_runtime::protocol::events::NarrationEvent::SystemMessage {
                    kind: agnt_runtime::protocol::events::NoticeKind::TurnError,
                    text,
                },
            );
            return Ok(());
        }
        self.rewrites.push(Rewrite::Compaction);
        let _ = self
            .bus
            .stream()
            .publish(SessionRecord::Compaction(CompactionRecord::Completed {
                source: Some(source),
                summary: "the sweep".to_string(),
            }));
        Ok(())
    }

    async fn uncompact(&mut self, _source: CompactionSource) -> core::result::Result<(), String> {
        self.rewrites.push(Rewrite::Uncompaction);
        Ok(())
    }
}

/// The double manages no MCP server: a scripted loop dispatches no toggle.
impl agnt_runtime::protocol::McpManagement for TranscriptRuntime {}

/// The double mints the session a `/new` dispatch asks for.
impl agnt_runtime::session::management::SessionState for TranscriptRuntime {
    fn new_session(&mut self) {
        self.rewrites.push(Rewrite::NewSession);
    }
}

/// The double switches nothing: a scripted loop asks for no picker.
impl ModelSwitching for TranscriptRuntime {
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

impl agnt_runtime::conversation::contracts::GateChannelSource for TranscriptRuntime {
    /// The double runs turns that ask nothing, so it keeps no gate.
    fn set_gate_channels(&mut self, _channels: Option<agnt_runtime::hook::GateChannels>) {}
}

impl agnt_runtime::conversation::contracts::PluginSession for TranscriptRuntime {
    async fn load_plugins(&mut self) {}

    fn observe_agent_events(
        &self,
        _agent_tx: &agnt_runtime::bus::AgentTx,
    ) -> Option<tokio::task::JoinHandle<()>> {
        None
    }

    fn observe_session_events(&mut self) -> Option<agnt_runtime::plugin::SessionObserver> {
        None
    }

    async fn shutdown_plugins(&mut self) {}

    fn plugin_summary(&self) -> Vec<agnt_runtime::bus::FactRecord> {
        self.plugin_summary.clone()
    }

    /// The registry the double's plugins declared: the session's own, read here
    /// through the same accessor the mode reads it by.
    fn plugin_commands(&self) -> Arc<BTreeMap<String, PluginCommand>> {
        Arc::new(self.plugin_commands.clone())
    }
}

/// Every application path, rooted at a directory no test writes to.
fn test_paths() -> agnt_runtime::config::Paths {
    let dir = std::path::PathBuf::from("/tmp/agnt-cli-tty-test");
    agnt_runtime::config::Paths {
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

/// One turn's records: the transcript's own rows, the streamed answer on the
/// text lane, and the boundaries the headless log draws rows for.
pub(super) fn turn_records() -> Vec<(Lane, SessionRecord)> {
    let inference = InferenceId::mint();
    let call = agnt_runtime::protocol::events::ToolCall::new(
        "read",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        r#"{"path":"src/plan.rs"}"#,
    );
    vec![
        (
            Lane::Event,
            SessionRecord::Session(SessionLifecycle::Started {
                session_id: SessionId::new("session-1"),
                hydrated: false,
            }),
        ),
        (
            Lane::Event,
            SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        ),
        (
            Lane::Event,
            SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome: ToolOutcome::Success {
                    text: "file contents".to_string(),
                },
                elapsed_millis: Some(12),
            }),
        ),
        (
            Lane::Text,
            SessionRecord::Inference(InferenceRecord::Chunk {
                inference,
                delta: "the answer".to_string(),
                aggregated: "the answer".to_string(),
            }),
        ),
        (
            Lane::Event,
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 42 }),
        ),
    ]
}

/// A policy with no suppression and the full content.
pub(super) fn policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

/// The tty surface's options, without a terminal.
pub(super) fn options() -> TtyModeOptions {
    TtyModeOptions {
        ui_policy: policy(),
        is_terminal: false,
        theme_name: agnt_render::ThemeName::default(),
    }
}

/// A peer task as the bridge hands it to the loop.
pub(super) fn peer_task(task_id: &str) -> ExternalTask {
    ExternalTask {
        task_id: task_id.to_string(),
        context_id: "ctx-1".to_string(),
        prompt: "[A2A] hello peer".to_string(),
        message: ExternalMessage {
            role: ExternalRole::User,
            parts: vec![ExternalPart::Text {
                text: "hello peer".to_string(),
            }],
            message_id: "msg-1".to_string(),
            extensions: None,
            metadata: None,
        },
        sender_url: "http://peer".to_string(),
        parent_task_id: None,
    }
}

/// A completion notification for `task_id`, carrying a record that binds to it.
pub(super) fn peer_completion(task_id: &str) -> Result<ExternalCompletion> {
    Ok(ExternalCompletion {
        task_id: task_id.to_string(),
        agent_label: "peer".to_string(),
        task: ExternalTaskRecord {
            id: task_id.to_string(),
            context_id: Some("ctx-9".to_string()),
            parent_task_id: None,
            status: ExternalTaskStatus {
                state: ExternalTaskState::Completed,
                timestamp: chrono::DateTime::from_timestamp(1_700_000_000, 0)
                    .ok_or("the fixture's timestamp is valid")?,
                // A message id that names the task would not be a message id.
                message: Some(ExternalMessage {
                    role: ExternalRole::Agent,
                    parts: vec![ExternalPart::Text {
                        text: "done".to_string(),
                    }],
                    message_id: "msg-status-1".to_string(),
                    extensions: None,
                    metadata: None,
                }),
            },
            history: None,
            artifacts: Vec::new(),
            created_at: None,
            metadata: None,
        },
    })
}

/// A context over the lanes as the bridge hands them over.
pub(super) fn bridged(
    task_rx: tokio::sync::mpsc::Receiver<ExternalTask>,
    completion_rx: tokio::sync::mpsc::Receiver<ExternalCompletion>,
) -> A2aContext {
    A2aContext {
        external_task_rx: Some(task_rx),
        external_completion_rx: Some(completion_rx),
        ..Default::default()
    }
}

// endregion: --- Fixtures

//! The scripted runtime the tty mode drives: it publishes one turn's records and
//! answers a fixed value.

use std::collections::BTreeMap;
use std::sync::Arc;

use agnt_kernel::plugin::PluginCommand;
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::conversation::turn::TurnEnd;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::{
    CompactionRecord, CompactionSource, PromptRecord, PromptStamps, SessionRecord,
};
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::protocol::persona::PersonaSummary;
use agnt_runtime::protocol::picker::ModelPickerOption;
use agnt_runtime::session::SessionInfo;
use agnt_runtime::session::management::SessionPersistence;
use serde_json::Value;

use super::tty_fixtures::Lane;

// region:    --- Types

/// A runtime that publishes one turn's records and answers a fixed value.
pub(crate) struct TranscriptRuntime {
    pub(crate) bus: agnt_runtime::bus::Bus,
    pub(crate) paths: agnt_runtime::config::Paths,
    pub(crate) agent_context: agnt_runtime::agent_context::AgentContext,
    pub(crate) records: Vec<(Lane, SessionRecord)>,
    /// The rewrites the router dispatched into this double, in order.
    pub(crate) rewrites: Vec<Rewrite>,
    /// The slash commands the session's plugins declared, keyed as the runtime
    /// keys them.
    pub(crate) plugin_commands: BTreeMap<String, PluginCommand>,
    /// The plugin load summary the double's host reported, in load order.
    pub(crate) plugin_summary: Vec<agnt_runtime::bus::FactRecord>,
    /// The MCP servers the double's runtime projects.
    pub(crate) mcp_servers: Vec<agnt_runtime::tools::mcp::runtime::McpServerLifecycle>,
    /// The working directory the double reports, when it reports one.
    pub(crate) caller_cwd: Option<std::path::PathBuf>,
    /// The reason the double's sweep gives for running nothing, when one is set:
    /// the availability gate's refusal, which is narrated and never persisted.
    pub(crate) compaction_refusal: Option<String>,
    /// The warning the double narrates while its turn runs, when one is set: the
    /// narration a turn owes a surface's status line and never a transcript row.
    pub(crate) turn_warning: Option<String>,
    /// The turn error the double's sweep narrates, when one is set: the narration a
    /// surface still paints a row for (:954).
    pub(crate) compaction_error: Option<String>,
    /// The session listing the double answers, or the reason it refuses.
    pub(crate) sessions: core::result::Result<Vec<SessionInfo>, String>,
}

/// One rewrite a dispatch performed on this double.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rewrite {
    Compaction,
    Uncompaction,
    NewSession,
}

impl TranscriptRuntime {
    pub(crate) fn new(records: Vec<(Lane, SessionRecord)>) -> Self {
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
            sessions: Ok(Vec::new()),
        }
    }

    /// The registry the session's plugins declared.
    pub(crate) fn with_plugin_command(mut self, command: PluginCommand) -> Self {
        self.plugin_commands.insert(command.name.clone(), command);
        self
    }

    /// The plugin load summary the double's host reported.
    pub(crate) fn with_plugin_facts(mut self, facts: Vec<agnt_runtime::bus::FactRecord>) -> Self {
        self.plugin_summary = facts;
        self
    }

    /// The MCP servers the double's runtime projects.
    pub(crate) fn with_mcp_servers(
        mut self,
        servers: Vec<agnt_runtime::tools::mcp::runtime::McpServerLifecycle>,
    ) -> Self {
        self.mcp_servers = servers;
        self
    }

    /// The working directory the double reports.
    pub(crate) fn with_caller_cwd(mut self, cwd: impl Into<std::path::PathBuf>) -> Self {
        self.caller_cwd = Some(cwd.into());
        self
    }

    /// The reason the sweep states instead of running: the gate's refusal.
    pub(crate) fn with_compaction_refusal(mut self, reason: impl Into<String>) -> Self {
        self.compaction_refusal = Some(reason.into());
        self
    }

    /// The warning the double narrates while its turn runs.
    pub(crate) fn with_turn_warning(mut self, text: impl Into<String>) -> Self {
        self.turn_warning = Some(text.into());
        self
    }

    /// The turn error the double's sweep narrates.
    pub(crate) fn with_compaction_error(mut self, text: impl Into<String>) -> Self {
        self.compaction_error = Some(text.into());
        self
    }

    /// The sessions the double lists.
    pub(crate) fn with_sessions(mut self, sessions: Vec<SessionInfo>) -> Self {
        self.sessions = Ok(sessions);
        self
    }

    /// The reason the double's session listing fails with.
    pub(crate) fn with_session_error(mut self, reason: impl Into<String>) -> Self {
        self.sessions = Err(reason.into());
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

// endregion: --- Types

// region:    --- Trait Implementations

impl CoreRuntime for TranscriptRuntime {
    async fn execute_turn(
        &mut self,
        prompt: String,
        _context: Option<String>,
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
            value: Value::String(prompt),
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

    /// The fresh catalog the double answers at command time: two rows no boot
    /// pool carries.
    fn fresh_model_catalog(&self) -> Vec<ModelPickerOption> {
        fresh_models()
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

    /// The double answers the listing it holds, or the reason it refuses.
    async fn list_sessions(
        &self,
        _cwd: &std::path::Path,
    ) -> core::result::Result<Vec<SessionInfo>, String> {
        self.sessions.clone()
    }
}

/// The double manages no MCP server: a scripted loop dispatches no toggle.
impl agnt_runtime::protocol::McpManagement for TranscriptRuntime {}

/// The double carries no plugin host: a scripted loop installs none.
impl agnt_runtime::plugin::PluginLoadTarget for TranscriptRuntime {}
impl agnt_runtime::protocol::ToolPermissionSnapshot for TranscriptRuntime {}

/// The double mints the session a `/new` dispatch asks for.
impl agnt_runtime::session::management::SessionState for TranscriptRuntime {
    fn new_session(&mut self) {
        self.rewrites.push(Rewrite::NewSession);
    }
}

/// The double switches nothing and rescans one fixed persona: a scripted loop asks for
/// no picker switch.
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

    /// The persona the double's live scan finds: one no boot pool carries.
    fn rescan_available_agents(&self) -> Vec<PersonaSummary> {
        fresh_agents()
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

// endregion: --- Trait Implementations

// region:    --- Support

/// The fresh model catalog the double answers at command time: two rows no boot
/// pool carries.
pub(crate) fn fresh_models() -> Vec<ModelPickerOption> {
    vec![model_option("fresh/alpha"), model_option("fresh/beta")]
}

/// The persona the double's live scan finds: one no boot pool carries.
pub(crate) fn fresh_agents() -> Vec<PersonaSummary> {
    vec![PersonaSummary {
        name: "fresh-agent".to_string(),
        description: Some("a persona added after boot".to_string()),
        builtin: false,
    }]
}

/// One fresh model catalog row.
fn model_option(identity: &str) -> ModelPickerOption {
    let (provider, model) = identity.split_once('/').unwrap_or((identity, identity));
    ModelPickerOption {
        provider: provider.to_string(),
        model: model.to_string(),
        identity: identity.to_string(),
        display: format!("{provider} / {model}"),
        active: false,
        context_window: None,
        max_output: None,
        cost: None,
        configured: true,
        provider_display_name: provider.to_string(),
        levels: Vec::new(),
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

// endregion: --- Support

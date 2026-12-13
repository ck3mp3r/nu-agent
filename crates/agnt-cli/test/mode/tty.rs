//! The TTY run's row set: the transcript a single turn paints, and the headless
//! log's rows that must never appear in it.

use std::io::Write;
use std::sync::{Arc, Mutex};

use super::*;

use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::conversation::turn::TurnEnd;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::{
    InferenceId, InferenceRecord, PromptRecord, PromptStamps, SessionId, SessionLifecycle,
    SessionRecord, ToolOutcome, ToolRecord, TurnRecord,
};
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};

// region:    --- Fixtures

/// The lane a fixture record rides: the event lane's discrete records, or the
/// text lane's streamed deltas.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lane {
    Event,
    Text,
}

/// A buffer a mode paints into and the test reads back.
#[derive(Clone, Default)]
struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl SharedBuffer {
    fn text(&self) -> String {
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
struct TranscriptRuntime {
    bus: agnt_runtime::bus::Bus,
    paths: agnt_runtime::config::Paths,
    agent_context: agnt_runtime::agent_context::AgentContext,
    records: Vec<(Lane, SessionRecord)>,
}

impl TranscriptRuntime {
    fn new(records: Vec<(Lane, SessionRecord)>) -> Self {
        Self {
            bus: agnt_runtime::bus::Bus::default(),
            paths: test_paths(),
            agent_context: agnt_runtime::agent_context::AgentContext::default(),
            records,
        }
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
        None
    }

    fn mcp_lifecycle_projection(&self) -> &[agnt_runtime::tools::mcp::runtime::McpServerLifecycle] {
        &[]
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

impl SessionPersistence for TranscriptRuntime {}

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
        Vec::new()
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
fn turn_records() -> Vec<(Lane, SessionRecord)> {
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
            SessionRecord::Prompt(PromptRecord {
                text: "hello there".to_string(),
                stamps: PromptStamps::default(),
                task_id: None,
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
fn policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN one turn runs as `--mode tty`, THEN the surface paints the transcript —
/// prompt, streamed answer, tool card — and none of the headless log's rows.
#[tokio::test]
async fn test_mode_tty_run_paints_the_transcript_and_no_log_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let capture = SharedBuffer::default();

    // -- Exec
    let value = run_tty_mode(
        &mut runtime,
        Some("hello there".to_string()),
        None,
        TtyModeOptions {
            ui_policy: policy(),
            is_terminal: false,
            theme_name: agnt_render::ThemeName::default(),
        },
        A2aContext::default(),
        capture.clone(),
    )
    .await
    .map_err(|e| format!("the tty turn must complete: {e}"))?;
    let frame = capture.text();

    // -- Check: the transcript is there.
    assert_eq!(
        value,
        Value::string("hello there", Span::unknown()),
        "the turn's response value is the mode's result"
    );
    for expected in [
        "[user] hello there",
        "the answer",
        "[tool] ✓ read → src/plan.rs",
    ] {
        assert!(
            frame.contains(expected),
            "the frame must carry {expected:?}:\n{frame}"
        );
    }

    // -- Check: none of the headless log's rows are there.
    for forbidden in ["turn started", "task completed", "✓ completed (tools="] {
        assert!(
            !frame.contains(forbidden),
            "a tty run must paint no {forbidden:?}:\n{frame}"
        );
    }
    assert!(
        !frame.lines().any(|line| line.trim_start().starts_with('{')),
        "a tty run must emit no JSON line:\n{frame}"
    );
    assert!(
        !frame.contains('\x1b'),
        "a run without a terminal writes no escape:\n{frame:?}"
    );
    Ok(())
}

// endregion: --- Tests

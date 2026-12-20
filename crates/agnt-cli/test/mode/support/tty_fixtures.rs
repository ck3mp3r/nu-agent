//! The tty mode's fixtures: the lanes a record rides and the buffer a mode paints
//! into, one scripted turn, and the policy, options and peer tasks the suites
//! feed the loop.

use std::io::Write;
use std::sync::{Arc, Mutex};

use agnt_runtime::orchestrator::external::{
    ExternalCompletion, ExternalMessage, ExternalPart, ExternalRole, ExternalTask,
    ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};
use agnt_runtime::protocol::events::{
    InferenceId, InferenceRecord, SessionId, SessionLifecycle, SessionRecord, ToolOutcome,
    ToolRecord, TurnRecord,
};
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};

use crate::mode::A2aContext;
use crate::mode::tty::TtyModeOptions;

use super::super::Result;

// region:    --- Types

/// The lane a fixture record rides: the event lane's discrete records, or the
/// text lane's streamed deltas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lane {
    Event,
    Text,
}

/// A buffer a mode paints into and the test reads back.
#[derive(Clone, Default)]
pub(crate) struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl SharedBuffer {
    pub(crate) fn text(&self) -> String {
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

// endregion: --- Types

// region:    --- Fixtures

/// One turn's records: the transcript's own rows, the streamed answer on the
/// text lane, and the boundaries the headless log draws rows for.
pub(crate) fn turn_records() -> Vec<(Lane, SessionRecord)> {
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
pub(crate) fn policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

/// The tty surface's options, without a terminal.
pub(crate) fn options() -> TtyModeOptions {
    TtyModeOptions {
        ui_policy: policy(),
        is_terminal: false,
        theme_name: agnt_render::ThemeName::default(),
    }
}

/// A peer task as the bridge hands it to the loop.
pub(crate) fn peer_task(task_id: &str) -> ExternalTask {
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
pub(crate) fn peer_completion(task_id: &str) -> Result<ExternalCompletion> {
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
pub(crate) fn bridged(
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

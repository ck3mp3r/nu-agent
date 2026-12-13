//! The structured JSON log surface.
//!
//! One JSON object per line, one fixed key set: the line a collector indexes, not
//! a row a reader reads. Every line comes from the same [`RenderInput`] the text
//! surface draws from, so the record decides which line is emitted and every
//! field is the datum the record carried. A fact the record does not carry is
//! JSON `null`; nothing here invents one.
//!
//! `event`, `level`, and `outcome` are enumerated here and never read from text:
//! an event is the variant this surface drew, and a disposition is the record's
//! own variant resolved to its wire name.

// region:    --- Modules

mod compaction;
mod permission;

// endregion: --- Modules

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use agnt_kernel::bus::{LifecycleEvent, NarrationEvent};
use agnt_kernel::{InferenceRecord, NoticeKind, SessionRecord, ToolRecord, ToolStatus, TurnRecord};

use crate::policy::{UiPolicy, Verbosity};

use super::token_totals::TokenTotals;
use super::{RenderInput, UiRenderer};

// region:    --- Types

/// The enumerated event identity of one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogEvent {
    Boot,
    TurnStarted,
    ToolStarted,
    ToolCompleted,
    AssistantMessage,
    TurnCompleted,
    TaskCompleted,
    TaskFailed,
    PermissionDenied,
    Compaction,
    Warning,
    Error,
}

/// The severity a line carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogLevel {
    Info,
    Warn,
    Error,
}

/// The disposition a line reports, when the record carried one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogOutcome {
    Success,
    Failed,
    Cancelled,
    Denied,
}

/// The token totals of one inference call, as the schema carries them.
#[derive(Debug, serde::Serialize)]
struct LogTokens {
    input: u64,
    output: u64,
    total: Option<u64>,
    thinking: Option<u64>,
}

/// One line of the structured log: the schema's fixed key set, in schema order.
///
/// Field order is the wire order, so a fixture can state the line byte for byte.
#[derive(Debug, serde::Serialize)]
struct LogLine<'a> {
    ts: i64,
    level: &'a str,
    event: &'a str,
    agent: Option<&'a str>,
    task_id: Option<&'a str>,
    tool: Option<&'a str>,
    outcome: Option<&'a str>,
    duration_ms: Option<u64>,
    tokens: Option<LogTokens>,
    summary: Option<String>,
    content: Option<String>,
}

/// The fields one event fills beyond the identities the surface tracks.
#[derive(Default)]
struct LogDetail<'a> {
    /// The task this line names, when the record names its own; the running
    /// turn's task answers otherwise.
    task_id: Option<&'a str>,
    tool: Option<&'a str>,
    outcome: Option<LogOutcome>,
    duration_ms: Option<u64>,
    tokens: Option<LogTokens>,
    /// The payload's head, for the rung that carries a summary instead of the
    /// whole body.
    summary: Option<String>,
    /// The event's own text, whole: what a tier withholds is withheld by leaving
    /// this empty, never by cutting a body that is carried.
    content: Option<String>,
}

/// The structured log surface: one JSON object per line over `writer`.
pub struct JsonLogRenderer<W: Write> {
    writer: W,
    policy: UiPolicy,
    /// The line stamp: the wall clock in production, a fixed reading under test.
    now_millis: fn() -> i64,
    /// The agent identity the boot line named; every later line carries it too.
    agent: Option<String>,
    /// The task the running turn answers, folded from the turn spine.
    task_id: Option<String>,
    /// The assistant text streamed for the call in flight: the head a
    /// `assistant_message` line carries.
    assistant: String,
    /// The token totals the turn now running has reported, folded from its calls.
    /// They reach the turn's own line once the tier carries the calls.
    token_totals: TokenTotals,
}

// endregion: --- Types

// region:    --- LogEvent: Impls

impl LogEvent {
    /// The event's wire name.
    fn name(self) -> &'static str {
        match self {
            Self::Boot => "boot",
            Self::TurnStarted => "turn_started",
            Self::ToolStarted => "tool_started",
            Self::ToolCompleted => "tool_completed",
            Self::AssistantMessage => "assistant_message",
            Self::TurnCompleted => "turn_completed",
            Self::TaskCompleted => "task_completed",
            Self::TaskFailed => "task_failed",
            Self::PermissionDenied => "permission_denied",
            Self::Compaction => "compaction",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

// endregion: --- LogEvent: Impls

// region:    --- LogLevel: Impls

impl LogLevel {
    /// The level's wire name.
    fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

// endregion: --- LogLevel: Impls

// region:    --- LogOutcome: Impls

impl LogOutcome {
    /// The outcome's wire name.
    fn name(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Denied => "denied",
        }
    }
}

// endregion: --- LogOutcome: Impls

// region:    --- JsonLogRenderer: Constructors

impl<W: Write> JsonLogRenderer<W> {
    /// A JSON surface over `writer`, stamping every line with `clock`.
    ///
    /// The clock is the composition root's: production hands over
    /// [`wall_clock`], a test hands over a fixed reading so its fixture can state
    /// the line byte for byte.
    pub fn new(writer: W, policy: UiPolicy, clock: fn() -> i64) -> Self {
        Self {
            writer,
            policy,
            now_millis: clock,
            agent: None,
            task_id: None,
            assistant: String::new(),
            token_totals: TokenTotals::default(),
        }
    }
}

// endregion: --- JsonLogRenderer: Constructors

// region:    --- JsonLogRenderer: Draw

impl<W: Write> JsonLogRenderer<W> {
    /// Draw the boot line: who came up, and the address it answers on.
    ///
    /// The address rides `content`: the schema carries no key of its own for it,
    /// and dropping it would leave the boot line unreadable to the operator who
    /// needs the URL.
    pub fn draw_ready(&mut self, agent: &str, local_url: &str) {
        self.agent = Some(agent.to_string());
        if self.policy.quiet {
            return;
        }
        self.push(
            LogEvent::Boot,
            LogLevel::Info,
            LogDetail {
                content: Some(local_url.to_string()),
                ..Default::default()
            },
        );
    }

    /// Draw one line, folding in the identities this surface is tracking.
    fn push(&mut self, event: LogEvent, level: LogLevel, detail: LogDetail<'_>) {
        let line = LogLine {
            ts: (self.now_millis)(),
            level: level.name(),
            event: event.name(),
            agent: self.agent.as_deref(),
            task_id: detail.task_id.or(self.task_id.as_deref()),
            tool: detail.tool,
            outcome: detail.outcome.map(LogOutcome::name),
            duration_ms: detail.duration_ms,
            tokens: detail.tokens,
            summary: detail.summary,
            content: detail.content,
        };
        if let Ok(encoded) = serde_json::to_string(&line) {
            let _ = self.writer.write_all(encoded.as_bytes());
            let _ = self.writer.write_all(b"\n");
        }
    }
}

// endregion: --- JsonLogRenderer: Draw

// region:    --- UiRenderer

impl<W: Write> UiRenderer for JsonLogRenderer<W> {
    fn draw(&mut self, input: RenderInput<'_>) {
        match &input {
            // The turn error is the one line no policy suppresses: it ends the
            // turn it reports, and a quiet log that swallowed it would hide the
            // reason the run stopped.
            RenderInput::Narration(NarrationEvent::SystemMessage {
                kind: NoticeKind::TurnError,
                text,
            }) => self.push(
                LogEvent::Error,
                LogLevel::Error,
                LogDetail {
                    content: Some(text.clone()),
                    ..Default::default()
                },
            ),
            // A warning is footer state the text surface draws only once the
            // operator raised the verbosity; the JSON line follows the same gate.
            RenderInput::Narration(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text,
            }) if !self.policy.quiet && self.policy.verbosity >= Verbosity::VeryVerbose => self
                .push(
                    LogEvent::Warning,
                    LogLevel::Warn,
                    LogDetail {
                        content: Some(text.clone()),
                        ..Default::default()
                    },
                ),
            // The assistant's text streams on the narration lane; the line is
            // drawn once, when the call completes and its usage has arrived.
            RenderInput::Narration(NarrationEvent::InferenceChunk { aggregated, .. })
                if !self.policy.quiet =>
            {
                self.assistant.clone_from(aggregated);
            }
            RenderInput::Narration(NarrationEvent::InferenceOutputReset) => self.assistant.clear(),
            _ if self.policy.quiet => {}
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::Started { .. })) => {
                self.assistant.clear();
            }
            // The answer's text is bucket-A: whole, at every tier, whatever the
            // verbosity. Its token totals are not — those ride the turn's own line.
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::Completed { usage })) => {
                self.token_totals.fold(usage);
                let content = (!self.assistant.is_empty()).then(|| self.assistant.clone());
                self.push(
                    LogEvent::AssistantMessage,
                    LogLevel::Info,
                    LogDetail {
                        content,
                        ..Default::default()
                    },
                );
                self.assistant.clear();
            }
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Started { call }))
                if self.policy.shows_tool_calls() =>
            {
                self.push(
                    LogEvent::ToolStarted,
                    LogLevel::Info,
                    LogDetail {
                        tool: Some(call.name.0.as_str()),
                        summary: Some(head(&call.arguments)),
                        ..Default::default()
                    },
                )
            }
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                elapsed_millis,
            })) if self.policy.shows_tool_calls() => {
                // The payload is the rung's own: the head rides `summary` once the
                // calls are carried, and the whole body only where the bodies open,
                // so a standing log states what a call did without dumping it.
                let summary = Some(head(outcome.text()));
                let content = self
                    .policy
                    .shows_tool_bodies()
                    .then(|| outcome.text().to_string());
                self.push(
                    LogEvent::ToolCompleted,
                    level_of_status(outcome.status()),
                    LogDetail {
                        tool: Some(call.name.0.as_str()),
                        outcome: Some(outcome_of_status(outcome.status())),
                        duration_ms: *elapsed_millis,
                        summary,
                        content,
                        ..Default::default()
                    },
                );
            }
            RenderInput::Record(SessionRecord::Turn(TurnRecord::Completed { duration_ms })) => {
                // The turn's task is the line's attribution, and the turn it
                // attributed is over: the fold keeps no id past the boundary. Its
                // token totals ride this line once the tier carries the calls —
                // one summed object per turn, never one per inference.
                let task_id = self.task_id.take();
                let tokens = self
                    .policy
                    .tier
                    .shows_calls()
                    .then(|| self.token_totals.drained());
                self.push(
                    LogEvent::TurnCompleted,
                    LogLevel::Info,
                    LogDetail {
                        task_id: task_id.as_deref(),
                        duration_ms: Some(*duration_ms),
                        tokens: tokens.flatten().map(log_tokens),
                        ..Default::default()
                    },
                );
            }
            RenderInput::Record(SessionRecord::Permission(record)) => self.draw_permission(record),
            RenderInput::Record(SessionRecord::Compaction(record)) => self.draw_compaction(record),
            RenderInput::Lifecycle(LifecycleEvent::TurnStarted { prompt, task_id }) => {
                self.task_id.clone_from(task_id);
                self.push(
                    LogEvent::TurnStarted,
                    LogLevel::Info,
                    LogDetail {
                        content: Some(prompt.clone()),
                        ..Default::default()
                    },
                );
            }
            RenderInput::Lifecycle(LifecycleEvent::TaskCompleted { task_id, output }) => self.push(
                LogEvent::TaskCompleted,
                LogLevel::Info,
                LogDetail {
                    task_id: Some(task_id.as_str()),
                    outcome: Some(LogOutcome::Success),
                    content: Some(output.clone()),
                    ..Default::default()
                },
            ),
            RenderInput::Lifecycle(LifecycleEvent::TaskFailed { task_id, error }) => self.push(
                LogEvent::TaskFailed,
                LogLevel::Error,
                LogDetail {
                    task_id: Some(task_id.as_str()),
                    outcome: Some(LogOutcome::Failed),
                    content: Some(error.clone()),
                    ..Default::default()
                },
            ),
            RenderInput::Lifecycle(LifecycleEvent::CompactionStarted { .. }) => {
                self.push(LogEvent::Compaction, LogLevel::Info, LogDetail::default())
            }
            _ => {}
        }
    }

    fn flush(&mut self) {
        let _ = self.writer.flush();
    }
}

// endregion: --- UiRenderer

// region:    --- Support

/// How much of a payload a summary carries: the head a collector can index, and
/// never the whole body.
const SUMMARY_HEAD_CHARS: usize = 200;

/// The head of `text`, bounded by [`SUMMARY_HEAD_CHARS`].
fn head(text: &str) -> String {
    text.chars().take(SUMMARY_HEAD_CHARS).collect()
}

/// The token totals of one call, as the schema carries them.
fn log_tokens(usage: agnt_kernel::Usage) -> LogTokens {
    LogTokens {
        input: usage.input_tokens,
        output: usage.output_tokens,
        total: usage.total_tokens,
        thinking: usage.reasoning_tokens,
    }
}

/// The wall clock in Unix milliseconds: the stamp every line carries in
/// production.
pub fn wall_clock() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// The severity a settled call's disposition carries.
fn level_of_status(status: ToolStatus) -> LogLevel {
    match status {
        ToolStatus::Success => LogLevel::Info,
        ToolStatus::Failed => LogLevel::Error,
        ToolStatus::Cancelled => LogLevel::Warn,
    }
}

/// The outcome a settled call's disposition names.
fn outcome_of_status(status: ToolStatus) -> LogOutcome {
    match status {
        ToolStatus::Success => LogOutcome::Success,
        ToolStatus::Failed => LogOutcome::Failed,
        ToolStatus::Cancelled => LogOutcome::Cancelled,
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/renderer/json_renderer/mod.rs"]
mod json_renderer_test;

// endregion: --- Tests

use agnt_kernel::bus::{
    ControlCommand, LifecycleEvent, NarrationEvent, PromptStamps, SharedUiAction,
};
use agnt_kernel::{CompactionSource, NoticeKind};

use crate::orchestrator::events::WorkerCommand;
use crate::orchestrator::stages::{OrchestrationContext, SlashHandler};
use crate::protocol::slash::{
    SlashCommand, SlashParseResult, parse_slash_command, resolve_plugin_prompt,
};

/// Processes slash commands and regular prompt submissions from the UI.
///
/// The stage handles every submission whatever the worker is doing: the
/// commands act at once, while an effect the worker performs (`/new`'s mint)
/// applies only after a running turn finishes, so the deferral is announced.
#[derive(Default)]
pub(crate) struct SlashStage;

impl SlashStage {
    /// Ask a surface to open one of its shared panels.
    ///
    /// The request is a control command: the surface that receives it owns what
    /// the panel looks like and how it opens. This stage only names the verb.
    fn request_panel(&self, action: SharedUiAction, ctx: &mut OrchestrationContext<'_>) {
        let _ = ctx
            .control
            .publish(ControlCommand::SharedUiAction { action });
    }

    /// Accept `prompt` as a turn: publish the intake row, then dispatch it.
    ///
    /// The intake row: this stage is where a prompt is accepted, so the spine's
    /// `PromptSubmitted` is published here, once, for every prompt. The stamps
    /// are what this boundary knows — a prompt that reaches the runtime through
    /// the surface carries no footer facts, so the record states absence.
    ///
    /// The caller supplies the task id of the A2A task whose prompt this is, so
    /// the turn is attributed to that task instead of a user submit. The id
    /// rides the command into the turn and back out on its result. The turn's
    /// own spine rows are published by the executor that runs it, so the
    /// attribution travels with the command. The payload rides its own slot: the
    /// model-facing record stays out of the prompt text this stage accepts.
    async fn accept_turn(
        &self,
        prompt: String,
        task_id: Option<String>,
        payload: Option<String>,
        ctx: &mut OrchestrationContext<'_>,
    ) {
        let _ = ctx.lifecycle.publish(LifecycleEvent::PromptSubmitted {
            text: prompt.clone(),
            task_id: task_id.clone(),
            stamps: PromptStamps::default(),
        });
        match ctx
            .worker_tx
            .send(WorkerCommand::ExecuteTurn {
                prompt,
                task_id,
                payload,
            })
            .await
        {
            Ok(()) => {
                *ctx.worker_active = true;
            }
            Err(_) => {
                log::error!("Interactive worker channel closed unexpectedly");
            }
        }
    }
}

impl SlashHandler for SlashStage {
    async fn handle(
        &mut self,
        prompt: String,
        task_id: Option<String>,
        payload: Option<String>,
        ctx: &mut OrchestrationContext<'_>,
    ) {
        if prompt.trim().is_empty() {
            return;
        }

        // A command the session's plugins declared is resolved first: it names
        // an instruction the model is told, never a host command, and the
        // registry is the session's own. A submission carrying a task id belongs
        // to an external task, so it runs on that task's turn and never resolves.
        if task_id.is_none()
            && let Some(prompt) = resolve_plugin_prompt(&prompt, ctx.plugin_commands)
        {
            self.accept_turn(prompt, None, payload, ctx).await;
            return;
        }

        match parse_slash_command(&prompt) {
            SlashParseResult::Command(SlashCommand::Compact) => {
                // A compaction request is a command to the loop owner: it
                // dispatches the sweep to the worker asynchronously.
                let _ = ctx.control.publish(ControlCommand::CompactionRequested {
                    source: CompactionSource::Manual,
                });
            }
            SlashParseResult::Command(SlashCommand::Uncompact) => {
                // An uncompaction is the mirror image: the loop owner dispatches
                // the undo to the worker asynchronously, like a compaction.
                let _ = ctx.control.publish(ControlCommand::UncompactRequested {
                    source: CompactionSource::Manual,
                });
            }
            SlashParseResult::Command(SlashCommand::New) => {
                // The mint happens in the worker: `new_session()` publishes the
                // session's own `Started` record and spine row, so the
                // transcript clear derives from the record rather than from a
                // command here. The worker serves its channel in order, so a
                // mint queued behind a running turn applies only when that turn
                // ends — the deferral is announced where the command arrives.
                if *ctx.worker_active {
                    let _ = ctx.narration.publish(NarrationEvent::SystemMessage {
                        kind: NoticeKind::Warning,
                        text: "/new applies after the current turn finishes".to_string(),
                    });
                }
                let _ = ctx.worker_tx.send(WorkerCommand::NewSession).await;
            }
            SlashParseResult::Command(SlashCommand::Help) => {
                self.request_panel(SharedUiAction::Help, ctx);
            }
            SlashParseResult::Command(SlashCommand::Stats) => {
                self.request_panel(SharedUiAction::RenderStats, ctx);
            }
            SlashParseResult::Command(SlashCommand::Status) => {
                self.request_panel(SharedUiAction::Status, ctx);
            }
            SlashParseResult::Command(SlashCommand::Mcp) => {
                self.request_panel(SharedUiAction::Mcps, ctx);
            }
            SlashParseResult::Command(SlashCommand::Models) => {
                self.request_panel(SharedUiAction::Models, ctx);
            }
            SlashParseResult::Command(SlashCommand::Agent) => {
                self.request_panel(SharedUiAction::Agents, ctx);
            }
            SlashParseResult::Command(SlashCommand::Session) => {
                self.request_panel(SharedUiAction::Sessions, ctx);
            }
            SlashParseResult::Command(SlashCommand::Theme) => {
                self.request_panel(SharedUiAction::Themes, ctx);
            }
            SlashParseResult::Command(SlashCommand::Skills) => {
                self.request_panel(SharedUiAction::Skills, ctx);
            }
            SlashParseResult::Command(SlashCommand::Plugins) => {
                self.request_panel(SharedUiAction::Plugins, ctx);
            }
            SlashParseResult::Command(SlashCommand::Tools) => {
                self.request_panel(SharedUiAction::Tools, ctx);
            }
            SlashParseResult::Unknown(command) => {
                // While the session's plugins load, a command a plugin declares is
                // not registered yet: the refusal names the load rather than
                // calling the command unknown.
                let text = if ctx.plugin_gate.is_pending() {
                    format!(
                        "Unknown slash command: {command} — the session's plugins are still loading, so a command a plugin declares is not registered yet"
                    )
                } else {
                    format!("Unknown slash command: {command}")
                };
                let _ = ctx.narration.publish(NarrationEvent::SystemMessage {
                    kind: NoticeKind::Warning,
                    text,
                });
            }
            SlashParseResult::NotSlash => {
                // Regular prompt: dispatch to worker.
                self.accept_turn(prompt, task_id, payload, ctx).await;
            }
        }
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/orchestrator/stages/slash.rs"]
mod slash_test;

#[cfg(test)]
#[path = "../../../test/orchestrator/stages/slash_tools.rs"]
mod slash_tools_test;

// endregion: --- Tests

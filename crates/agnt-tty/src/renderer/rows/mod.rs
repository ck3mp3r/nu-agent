//! The rows this surface prints: what a datum becomes on a terminal line.
//!
//! The label helpers live in the `labels` submodule: a record's enum becomes the
//! words a terminal shows. What is here derives a row from the record's own
//! fields and writes it through one cursor discipline, so a block that interrupts
//! the running glyph gets the whole line and gives it back under the block.

// region:    --- Modules

pub(super) mod labels;

// endregion: --- Modules

use std::io::Write;

use agnt_kernel::bus::{LifecycleEvent, NarrationEvent};
use agnt_kernel::{
    AutoResolution, CompactionRecord, NoticeKind, PermissionRecord, SessionRecord, ToolCall,
    ToolRecord, ToolStatus,
};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::ir::{Display, StyleHint};
use agnt_render::transcript::renderer::ItemStatus;

use crate::ansi::{style_text, styled_line};
use crate::formatter::ToolEndView;
use crate::policy::Verbosity;

use super::backend::{USER_PREFIX, tool_call_row, tool_head, tool_status};
use super::{RenderInput, StderrUiRenderer};
use labels::{
    ToolSourceLabel, auto_resolution_text, compaction_source_text, summary_preview,
    tool_error_text, turn_open_row,
};

// region:    --- Rows

impl<W: Write> StderrUiRenderer<W> {
    pub(super) fn render_input_line(&self, input: &RenderInput<'_>) -> Option<String> {
        match input {
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Started { call, .. })) => {
                if !self.policy.shows_tool_calls() || self.spinner.is_enabled() {
                    None
                } else {
                    // The row the entry-model backends draw for a running call:
                    // the family decoration, the shared running glyph, and the
                    // tool's own call line. The source joins it at the verbose
                    // levels, where it is a diagnostic.
                    let row = styled_line(&tool_call_row(call, false), self.use_color, &self.theme);
                    let head = tool_head(ItemStatus::InProgress, self.now_millis());
                    let source = if self.policy.verbosity >= Verbosity::Verbose {
                        format!(" ({})", call.source.label())
                    } else {
                        String::new()
                    };
                    Some(format!("{head}{row}{source}"))
                }
            }
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                ..
            })) => {
                if !self.policy.shows_tool_calls() {
                    None
                } else {
                    // The settled row is the same projection the running row
                    // used, with the call's own disposition glyph. The detail
                    // the verbosity asks for hangs below it — unless the card
                    // already drew exactly this body, which would be the same
                    // text twice.
                    let display = call.result_body(Some(outcome.text()), outcome.status());
                    let row = styled_line(
                        &tool_call_row(call, display.is_some()),
                        self.use_color,
                        &self.theme,
                    );
                    let head = tool_head(tool_status(outcome.status()), 0);
                    let row = format!("{head}{row}");
                    Some(
                        ToolEndView {
                            row: &row,
                            verbosity: self.policy.verbosity,
                            shows_result: self.policy.shows_tool_bodies()
                                && !self.repeats_card(outcome.text()),
                            success: outcome.status() == ToolStatus::Success,
                            arguments: &call.arguments,
                            result: outcome.text(),
                            error_kind: outcome.error().map(|error| tool_error_text(error.kind)),
                            message: outcome.error().map(|error| error.message.as_str()),
                        }
                        .format(),
                    )
                }
            }
            RenderInput::Record(SessionRecord::Permission(record)) => {
                if self.policy.quiet {
                    None
                } else {
                    self.permission_line(record)
                }
            }
            RenderInput::Record(SessionRecord::Compaction(record)) => {
                if self.policy.quiet {
                    None
                } else {
                    self.compaction_line(record)
                }
            }
            RenderInput::Record(SessionRecord::Turn(_)) => {
                if self.policy.quiet {
                    None
                } else {
                    Some(format!("✓ completed (tools={})", self.tools_this_turn))
                }
            }
            RenderInput::Narration(NarrationEvent::SystemMessage { kind, text }) => match kind {
                NoticeKind::Warning => {
                    if self.policy.verbosity >= Verbosity::VeryVerbose {
                        Some(format!("warning: {text}"))
                    } else {
                        None
                    }
                }
                // A system line is transcript content: its row comes from the
                // persisted record, never from a narration event.
                NoticeKind::System => None,
                NoticeKind::TurnError => Some(format!("Error: {text}")),
            },
            RenderInput::Narration(NarrationEvent::CompactionSummaryChunk { .. }) => None,
            RenderInput::Record(SessionRecord::Inference(_)) => None,
            RenderInput::Lifecycle(LifecycleEvent::CompactionStarted { source }) => {
                if self.policy.quiet {
                    None
                } else {
                    Some(style_text(
                        &format!(
                            "compaction: source={} status=running",
                            compaction_source_text(*source)
                        ),
                        &StyleHint::Muted,
                        &self.theme,
                        self.use_color,
                    ))
                }
            }
            // The block opens where a reader looks first: the prompt the turn was
            // started for, in the entry model's user decoration, and then the
            // boundary's attribution — the task this turn answers, when one
            // queued it. Both rows are the record's own fields; nothing is parsed
            // out of the prompt.
            RenderInput::Lifecycle(LifecycleEvent::TurnStarted { prompt, task_id })
                if !self.policy.quiet =>
            {
                let prompt_row = style_text(
                    &format!("{USER_PREFIX}{prompt}"),
                    &StyleHint::Normal,
                    &self.theme,
                    self.use_color,
                );
                let boundary = style_text(
                    &turn_open_row(task_id.as_deref()),
                    &StyleHint::Muted,
                    &self.theme,
                    self.use_color,
                );
                Some(format!("{prompt_row}\n{boundary}"))
            }
            RenderInput::Lifecycle(LifecycleEvent::TaskCompleted { task_id, .. })
                if !self.policy.quiet =>
            {
                Some(style_text(
                    &format!(
                        "{} task completed (task={task_id})",
                        ItemStatus::Done.indicator_char(0)
                    ),
                    &StyleHint::Success,
                    &self.theme,
                    self.use_color,
                ))
            }
            RenderInput::Lifecycle(LifecycleEvent::TaskFailed { task_id, error })
                if !self.policy.quiet =>
            {
                Some(style_text(
                    &format!(
                        "{} task failed (task={task_id}) error={error}",
                        ItemStatus::Failed.indicator_char(0)
                    ),
                    &StyleHint::Error,
                    &self.theme,
                    self.use_color,
                ))
            }
            RenderInput::Lifecycle(_) => None,
            _ => None,
        }
    }

    /// The permission rows, field for field from the record the gate published.
    fn permission_line(&self, record: &PermissionRecord) -> Option<String> {
        match record {
            PermissionRecord::Requested {
                request_id,
                call,
                rule_identity,
                summary,
                ..
            } => Some(format!(
                "permission requested: request_id={} tool={} source={} rule={rule_identity} summary={summary}",
                request_id.as_str(),
                call.display_name(),
                call.source.label()
            )),
            PermissionRecord::Decided {
                request_id,
                decision,
                rule_identity,
            } => Some(format!(
                "permission decision: request_id={} decision={} rule={rule_identity}",
                request_id.as_str(),
                decision.as_str()
            )),
            PermissionRecord::TimedOut { request_id } => Some(format!(
                "permission timeout: request_id={} action=deny",
                request_id.as_str()
            )),
            PermissionRecord::Ignored { request_id, reason } => Some(format!(
                "permission decision ignored: request_id={} reason={reason}",
                request_id.as_str()
            )),
            PermissionRecord::Cancelled {
                request_id,
                rule_identity,
            } => Some(format!(
                "permission request cancelled: request_id={} rule={rule_identity}",
                request_id.as_str()
            )),
            PermissionRecord::AutoResolved {
                rule_identity,
                action,
                reason,
                ..
            } => match action {
                // An allow is the ordinary outcome of a gate with no one to ask,
                // and the call's own settled row already states it: a row per
                // allowed call would be one line of noise per tool call. The
                // refusal is the one case nothing else states, so it prints.
                AutoResolution::Allow => None,
                AutoResolution::Deny => Some(match reason {
                    Some(reason) => format!(
                        "permission auto-resolved: rule={rule_identity} action={} reason={reason}",
                        auto_resolution_text(*action)
                    ),
                    None => format!(
                        "permission auto-resolved: rule={rule_identity} action={}",
                        auto_resolution_text(*action)
                    ),
                }),
            },
        }
    }

    /// The compaction rows. The preview is derived here: the record carries the
    /// whole summary, and a terminal row shows its head.
    fn compaction_line(&self, record: &CompactionRecord) -> Option<String> {
        match record {
            CompactionRecord::Requested { .. } | CompactionRecord::SummaryChunk { .. } => None,
            CompactionRecord::Started { source } => Some(style_text(
                &format!(
                    "compaction: source={} status=running",
                    compaction_source_text(*source)
                ),
                &StyleHint::Muted,
                &self.theme,
                self.use_color,
            )),
            CompactionRecord::Completed { source, summary } => {
                // A record that names no source is a replayed one: the row shows
                // its summary alone rather than guessing where the sweep came
                // from.
                let preview = summary_preview(summary);
                let line = match source {
                    Some(source) => format!(
                        "compaction: source={} preview={preview}",
                        compaction_source_text(*source)
                    ),
                    None => format!("compaction: preview={preview}"),
                };
                Some(style_text(
                    &line,
                    &StyleHint::Success,
                    &self.theme,
                    self.use_color,
                ))
            }
            CompactionRecord::Failed { source, message } => Some(style_text(
                &format!(
                    "compaction: source={} status=failed message={message}",
                    compaction_source_text(*source)
                ),
                &StyleHint::Error,
                &self.theme,
                self.use_color,
            )),
            CompactionRecord::Uncompacted { source } => Some(style_text(
                &format!(
                    "compaction: source={} status=undone",
                    compaction_source_text(*source)
                ),
                &StyleHint::Muted,
                &self.theme,
                self.use_color,
            )),
        }
    }
}

// endregion: --- Rows

// region:    --- Writes

impl<W: Write> StderrUiRenderer<W> {
    pub(super) fn write_line(&mut self, line: &str) {
        let _ = self.writer.write_all(line.as_bytes());
        let _ = self.writer.write_all(b"\n");
    }

    /// Render a tool's display: the shared `Display` projection, painted row by
    /// row through the same ANSI painter the entry-model backend uses. The
    /// projection is where the title, label and stats rows are built and where
    /// each `ContentKind` routes — diff bodies through syntect, code through its
    /// token channels, verbatim text untouched — so this surface draws what the
    /// TUI draws, and no row is a raw line scan of the section text.
    pub(super) fn render_tool_display(&mut self, display: &Display) {
        if !self.policy.shows_tool_bodies() {
            return;
        }
        for line in display.project_lines() {
            let row = styled_line(&line, self.use_color, &self.theme);
            self.write_line(&row);
        }
    }

    /// Draw the card a pending call's arguments form, while the call runs.
    ///
    /// The card is computed on demand: the runtime classifies the call and plans
    /// the preview, and this drawer derives the rows from the call and that
    /// content — nothing is stored, and the record carries no card. A call whose
    /// arguments form no card, a name that is not a builtin, and a surface that
    /// was handed no cwd all draw the call line alone.
    pub(super) fn draw_pending_preview(&mut self, call: &ToolCall) {
        // A fresh call has drawn no card: whatever the last one left is not this
        // call's, and a completion may not claim it.
        self.card_content = None;
        // The body policy answers first: a surface that hides bodies draws no card,
        // so it pays none of the card's cost — no cwd resolution, no argument
        // parse, no classification, and no file read for an `edit`.
        if !self.policy.shows_tool_bodies() {
            return;
        }
        let Some(cwd) = self.session_cwd.as_deref() else {
            return;
        };
        let Some(output) = agnt_runtime::tools::handler::pre_authorize_from_call_arguments(
            call.name.0.as_str(),
            &call.arguments,
            cwd,
        ) else {
            return;
        };
        let Some(display) = call.preview_body(output.preview.as_deref()) else {
            return;
        };

        // The card is a block of rows, so the running glyph gives up the line for
        // the whole block and returns under it.
        let interrupted = self.spinner.is_active();
        if interrupted {
            self.clear_spinner_line();
        }
        self.render_tool_display(&display);
        self.card_content = output.preview;
        if interrupted {
            self.draw_spinner();
        }
    }

    /// Whether `body` repeats the content the pending card already drew, byte for
    /// byte.
    ///
    /// The one fact the cut needs is the string this surface fed the card; the
    /// comparison is equality between that string and the completion's, never a
    /// reading of the rows either one painted.
    pub(super) fn repeats_card(&self, body: &str) -> bool {
        self.card_content.as_deref() == Some(body)
    }

    /// Draw the turn's summed token row, on the surface that draws one.
    ///
    /// The standing log's row: one line per turn, under the answer and above the
    /// turn-end row, however many calls the turn ran. A painted surface draws a
    /// row per call instead, so its fold is dropped here unread.
    pub(super) fn draw_turn_tokens(&mut self) {
        let Some(usage) = self.token_totals.drained() else {
            return;
        };
        if !self.kind.is_standing() || !self.policy.tier.shows_calls() || self.policy.quiet {
            return;
        }
        let Some(total_tokens) = usage.total_tokens.filter(|total| *total > 0) else {
            return;
        };
        let thinking = usage
            .reasoning_tokens
            .map(|tokens| format!(" + {tokens} thinking"))
            .unwrap_or_default();
        let line = format!(
            "  {total_tokens} tokens ({} in + {} out){thinking}",
            usage.input_tokens, usage.output_tokens
        );
        let styled = style_text(&line, &StyleHint::Muted, &self.theme, self.use_color);
        self.with_persistent_line(&styled);
    }

    pub(super) fn with_persistent_line(&mut self, line: &str) {
        let was_active = self.spinner.is_active();
        if was_active {
            self.clear_spinner_line();
        }
        self.write_line(line);
        if was_active {
            self.draw_spinner();
        }
    }
}

// endregion: --- Writes

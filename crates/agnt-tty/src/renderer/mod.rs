// region:    --- Modules

pub mod backend;
pub mod entries;
mod json_renderer;
mod live_rows;
mod rows;
mod streamed_markdown;
mod token_totals;
mod ui_renderer;

pub use json_renderer::{JsonLogRenderer, wall_clock};
pub use ui_renderer::{RenderInput, UiRenderer};

// endregion: --- Modules

#[cfg(test)]
#[path = "../../test/renderer/contract.rs"]
mod contract_test;
#[cfg(test)]
#[path = "../../test/renderer/drive_mode.rs"]
mod drive_mode_test;
#[cfg(test)]
#[path = "../../test/renderer/noise.rs"]
mod noise_test;
#[cfg(test)]
#[path = "../../test/renderer/streaming/test.rs"]
mod streaming_test;
#[cfg(test)]
#[path = "../../test/renderer/tiers.rs"]
mod tiers_test;

use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{InferenceRecord, NoticeKind, SessionRecord, ToolRecord};
use agnt_render::catalog::{LaneKind, LaneLine};
use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::ir::StyleHint;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Theme, tool_view::ToolView};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::markdown_buffer::StreamingMarkdownBuffer;
use crate::policy::{SurfaceKind, UiPolicy};
use crate::spinner::SpinnerState;
use crate::view::TtyView;

use streamed_markdown::StreamedMarkdown;
use token_totals::TokenTotals;

pub struct StderrUiRenderer<W: Write> {
    writer: W,
    policy: UiPolicy,
    spinner: SpinnerState,
    tick_gate: SystemTickGate,
    /// The tool call this surface is running, when one is: its row is the shared
    /// call projection's, never a re-derived summary.
    active_call: Option<agnt_kernel::ToolCall>,
    streaming_started: bool,
    streaming_printed_len: usize,
    /// The whole streamed message so far, and the byte length of it whose
    /// constructs are closed. The markdown projection reads only that prefix:
    /// what the buffer is still holding back is not projected at all.
    stream_markdown: String,
    stream_safe_len: usize,
    /// The rows of the streamed block already on screen.
    streamed: StreamedMarkdown,
    /// A reasoning rail whose call is still thinking: its row carries the shared
    /// running glyph until the call settles.
    rail_open: bool,
    /// How many terminal lines the live row holds: a call whose rail splits into
    /// a name line and a payload line paints both, and the repaint clears them
    /// all before it writes again.
    live_rows: usize,
    /// The clock the running glyphs animate at: the shared projection takes a
    /// millisecond reading and cycles one frame per 100 ms.
    started_at: Instant,
    /// The dispatched calls in the turn now running: the count the completion
    /// row reports. It folds from `ToolRecord::Started`, the same way the hook
    /// runner's turn fold counts them.
    tools_this_turn: usize,
    /// The token totals the turn now running has reported, folded from the calls
    /// it ran. A standing log states them once, at the turn's end.
    token_totals: TokenTotals,
    /// The kind of log this drawer paints: the standing log, or one turn's paint.
    kind: SurfaceKind,
    /// The content the pending card drew for the call now running, when it drew
    /// one. A completion whose body repeats it byte for byte is the same diff
    /// twice, and the surface keeps the one it already printed.
    card_content: Option<String>,
    markdown_buffer: StreamingMarkdownBuffer,
    /// The columns this surface paints at: the width the mode resolved for it, so the
    /// streamed markdown projects at the terminal's width instead of leaving the wrap
    /// to the terminal.
    columns: usize,
    theme: Theme,
    use_color: bool,
    /// The session's working directory, when the surface was handed one: the base
    /// a pending call's relative path resolves against. The mode boundary owns the
    /// value and this crate never resolves one of its own.
    session_cwd: Option<PathBuf>,
}

trait TickGate {
    fn allow_tick(&mut self) -> bool;
}

#[derive(Debug, Clone)]
struct SystemTickGate {
    interval: Duration,
    last_tick: Option<Instant>,
}

impl SystemTickGate {
    fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_tick: None,
        }
    }
}

impl TickGate for SystemTickGate {
    fn allow_tick(&mut self) -> bool {
        let now = Instant::now();
        match self.last_tick {
            None => {
                self.last_tick = Some(now);
                true
            }
            Some(last) if now.duration_since(last) >= self.interval => {
                self.last_tick = Some(now);
                true
            }
            Some(_) => false,
        }
    }
}

impl<W: Write> StderrUiRenderer<W> {
    pub fn new(writer: W, policy: UiPolicy, stderr_is_tty: bool, theme: Theme) -> Self {
        let spinner_enabled = stderr_is_tty && policy.allows_spinner();
        Self {
            writer,
            policy,
            spinner: SpinnerState::new(spinner_enabled),
            tick_gate: SystemTickGate::new(Duration::from_millis(80)),
            active_call: None,
            streaming_started: false,
            streaming_printed_len: 0,
            stream_markdown: String::new(),
            stream_safe_len: 0,
            streamed: StreamedMarkdown::default(),
            rail_open: false,
            live_rows: 0,
            started_at: Instant::now(),
            tools_this_turn: 0,
            token_totals: TokenTotals::default(),
            kind: SurfaceKind::SingleTurn,
            card_content: None,
            markdown_buffer: StreamingMarkdownBuffer::default(),
            columns: crate::transcript_view::DEFAULT_WIDTH,
            theme,
            use_color: stderr_is_tty,
            session_cwd: None,
        }
    }

    /// Hand the renderer the session's working directory.
    ///
    /// A builtin call's arguments name paths relative to the directory it runs
    /// in, so the pending card plans them there. The value is the mode boundary's
    /// — this crate never resolves one of its own.
    pub fn with_cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.session_cwd = Some(cwd.into());
        self
    }

    /// Hand the renderer the columns it paints at: the width the mode resolved for
    /// this surface, or the fallback a run without a terminal keeps. The mode owns
    /// the probe — the same one the transcript view is built at — so this crate
    /// reads no terminal of its own.
    pub fn with_columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Hand the renderer the kind of log it paints.
    ///
    /// The standing log folds a turn's cost into one row at the turn's end and
    /// drops the rail's own timing line; one turn's paint prints each call's own
    /// row and keeps the rail. The mode boundary knows which surface it built, so
    /// the choice arrives here and the drawer never infers it.
    pub fn with_surface_kind(mut self, kind: SurfaceKind) -> Self {
        self.kind = kind;
        self
    }

    /// Draw the boot-complete row: who came up, where it answers, and that it is
    /// ready.
    ///
    /// One row, drawn once, before the drain starts — through the same writer,
    /// theme and policy every other row uses. `-q` suppresses it, the same
    /// override that suppresses every row.
    pub fn draw_ready(&mut self, agent: &str, local_url: &str) {
        if self.policy.quiet {
            return;
        }
        let line = StyleHint::Success.style(
            &format!("agent={agent} ready url={local_url}"),
            &self.theme,
            self.use_color,
            None,
        );
        self.with_persistent_line(&line);
    }
}

impl<W: Write> UiRenderer for StderrUiRenderer<W> {
    fn draw(&mut self, input: RenderInput<'_>) {
        match &input {
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::Started { .. }))
                if self.spinner.is_enabled() =>
            {
                self.active_call = None;
                self.reset_streaming();
                self.spinner.start();
                self.draw_spinner();
            }
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Started { call, .. }))
                if self.spinner.is_enabled() && !self.policy.quiet =>
            {
                self.tools_this_turn += 1;
                self.active_call = Some(call.clone());

                self.spinner.start();
                self.draw_spinner();
            }
            RenderInput::Narration(NarrationEvent::InferenceChunk { aggregated, .. }) => {
                if self.policy.quiet {
                    return;
                }
                if !self.streaming_started {
                    self.streaming_started = true;
                }
                if aggregated.len() > self.streaming_printed_len {
                    let delta = &aggregated[self.streaming_printed_len..];
                    self.streaming_printed_len += delta.len();
                    self.stream_markdown.clear();
                    self.stream_markdown.push_str(aggregated);
                    self.stream_safe_len += self.markdown_buffer.push(delta).len();
                    self.paint_streamed(false);
                }
            }
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::ReasoningChunk {
                ..
            })) => {
                // The rail opens on the call's first reasoning delta and keeps one
                // live row until the call settles: the shared running glyph in
                // front of the rail's own name.
                if self.policy.quiet {
                    return;
                }
                if !self.rail_open {
                    self.rail_open = true;
                    self.spinner.start();
                }
                self.draw_spinner();
            }
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::ReasoningSettled {
                thinking,
                redacted,
                elapsed_millis,
                ..
            })) => {
                // The rail's timing line is the drawer's own feedback, not a log
                // datum: the turn's events already carry how long the call took.
                // The standing log cuts it at every rung; the painted surface
                // keeps it, and the rail it closes.
                self.close_rail();
                if self.policy.quiet || self.kind.is_standing() {
                    return;
                }
                let settled = ReasoningEntry {
                    status: ItemStatus::Done,
                    thinking: thinking.clone(),
                    redacted: *redacted,
                    elapsed_millis: *elapsed_millis,
                };
                let rail = settled.call_row();
                let row = rail.styled_line(self.use_color, &self.theme);
                let head = LaneLine::new(LaneKind::Reasoning)
                    .head(Some(settled.status.indicator_char(0)), false)
                    .with_glyph_hint(settled.status.hint());
                let head = rail.styled_head(&head, self.use_color, &self.theme);
                self.write_line(&format!("{head}{row}"));
            }
            RenderInput::Narration(NarrationEvent::InferenceOutputReset) => {
                // The call's streamed output was provisional and the retry
                // replaces it: the block closes and the cursor and the buffer
                // start clean, so the retry's text is never sliced against the
                // discarded provisional length.
                if self.spinner.is_active() {
                    self.clear_spinner_line();
                    self.spinner.stop();
                    self.active_call = None;
                }
                self.reset_streaming();
            }
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Completed { .. }))
                if self.spinner.is_active() =>
            {
                self.clear_spinner_line();
                self.spinner.stop();
                self.active_call = None;
            }
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                ..
            })) if self.policy.shows_tool_bodies() => {
                // The card this call drew may already be the body the completion
                // carries: an edit plans its diff before it writes it, and the
                // result repeats that diff byte for byte. The compare is the two
                // strings this surface itself held — no rendered row is read, and
                // no tool is named.
                if !self.repeats_card(outcome.text())
                    && let Some(display) = call.result_body(Some(outcome.text()), outcome.status())
                {
                    self.render_tool_display(&display);
                }
            }
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::Completed { usage })) => {
                // The call is over: the streamed block's last row is final, and
                // the spinner it kept for feedback gives the line up.
                let streamed = self.streaming_started || self.streaming_printed_len > 0;
                if self.spinner.is_active() {
                    self.clear_spinner_line();
                    self.spinner.stop();
                    self.active_call = None;
                }
                self.reset_streaming();
                if self.kind.is_standing() {
                    // The standing log states a turn's cost once: the call's own
                    // totals are folded, and the turn's end prints the sum.
                    self.token_totals.fold(usage);
                } else if streamed
                    && !self.policy.quiet
                    && let Some(total_tokens) = usage.total_tokens.filter(|total| *total > 0)
                {
                    // The reasoning count joins the line only when the wire
                    // reported one: an absent count stays absent.
                    let thinking = usage
                        .reasoning_tokens
                        .map(|tokens| format!(" + {tokens} thinking"))
                        .unwrap_or_default();
                    let line = format!(
                        "  {total_tokens} tokens ({} in + {} out){thinking}",
                        usage.input_tokens, usage.output_tokens
                    );
                    let styled = StyleHint::Muted.style(&line, &self.theme, self.use_color, None);
                    self.write_line(&styled);
                }
            }
            RenderInput::Record(SessionRecord::Turn(_)) if self.spinner.is_active() => {
                self.clear_spinner_line();
                self.spinner.stop();
                self.active_call = None;

                self.reset_streaming();
            }
            RenderInput::Narration(NarrationEvent::SystemMessage {
                kind: NoticeKind::TurnError,
                ..
            }) if self.spinner.is_active() => {
                self.clear_spinner_line();
                self.spinner.stop();
                self.active_call = None;
            }
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::Stopped { .. }))
                if self.spinner.is_active() =>
            {
                self.clear_spinner_line();
                self.spinner.stop();
                self.active_call = None;
            }
            RenderInput::Record(SessionRecord::Turn(_)) if self.streaming_started => {
                self.reset_streaming();
            }
            _ => {}
        }

        // The turn's own row is drawn from the fold, so the fold resets only
        // after that row has been rendered.
        let is_turn_end = matches!(input, RenderInput::Record(SessionRecord::Turn(_)));
        if is_turn_end {
            self.draw_turn_tokens();
        }
        if let Some(line) = self.render_input_line(&input) {
            self.with_persistent_line(&line);
        }
        // A running call's card hangs under its own row, computed while the call
        // is pending and gone from the surface once the completion takes over.
        if let RenderInput::Record(SessionRecord::Tool(ToolRecord::Started { call, .. })) = &input {
            self.draw_pending_preview(call);
        }
        if is_turn_end {
            self.tools_this_turn = 0;
        }
        // A settled call's card is spent: the row and the body above both had
        // their chance to compare against it, and the next completion may not
        // claim it.
        if matches!(
            input,
            RenderInput::Record(SessionRecord::Tool(ToolRecord::Completed { .. }))
        ) {
            self.card_content = None;
        }
    }

    fn flush(&mut self) {
        let _ = self.writer.flush();
    }

    fn tick(&mut self) {
        if self.spinner.is_active() && self.tick_gate.allow_tick() {
            self.draw_spinner();
        }
    }
}

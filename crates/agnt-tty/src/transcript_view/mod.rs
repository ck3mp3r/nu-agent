//! The TTY transcript view: one turn's records folded into the entry model and
//! painted as text rows.
//!
//! This is the TUI's transcript, drawn as text: message blocks, one card per tool
//! call, the reasoning rail, and the entry spacing the planner decides. The fold
//! is [`TranscriptFold`]; the view is the surface that owns the terminal, the
//! width and the paint.

// region:    --- Modules

mod fold;

pub(crate) use fold::TranscriptFold;

// endregion: --- Modules

use std::io::Write;
use std::time::{Duration, Instant};

use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{LayoutPlanner, RenderBackend, Theme};

use crate::TtyBackend;
use crate::ansi::styled_line;
use crate::policy::UiPolicy;
use crate::renderer::backend::{reasoning_row, tool_call_row, tool_head};
use crate::renderer::{RenderInput, UiRenderer};
use crate::spinner::SpinnerState;

// region:    --- Types

/// The width a run without a terminal paints at: the TUI's own fallback, so a
/// piped run keeps the transcript a terminal of that width would have shown.
pub const DEFAULT_WIDTH: usize = 120;

/// How often the surface repaints its live row.
const LIVE_ROW_INTERVAL: Duration = Duration::from_millis(80);

/// One turn's transcript, painted on `writer` when the turn is over.
///
/// The surface folds the records the turn publishes and paints the whole frame
/// once: a single turn is a bounded transcript, and entries land append-mostly,
/// so no live redraw of the frame is needed. The one row that stays live while a
/// call runs is the running call, which needs no plan: it owns the terminal line
/// until the frame takes it.
pub struct TranscriptView<W: Write> {
    writer: W,
    fold: TranscriptFold,
    theme: Theme,
    width: usize,
    use_color: bool,
    spinner: SpinnerState,
    started_at: Instant,
    last_live_paint: Option<Instant>,
    /// Whether a live row currently holds the terminal line: only a row that was
    /// painted is cleared, so a piped run writes no cursor escape.
    live_painted: bool,
}

// endregion: --- Types

// region:    --- Constructors

impl<W: Write> TranscriptView<W> {
    /// A view painting on `writer` at `columns`.
    ///
    /// `is_terminal` is the whole colour and live-row decision: a pipe takes no
    /// escape and no spinner, and its frame is the content alone. The width and
    /// the theme are the mode's to resolve — this surface owns neither.
    pub fn new(
        writer: W,
        columns: usize,
        is_terminal: bool,
        policy: UiPolicy,
        theme: Theme,
    ) -> Self {
        Self {
            writer,
            fold: TranscriptFold::default(),
            theme,
            width: columns.max(1),
            use_color: is_terminal,
            spinner: SpinnerState::new(is_terminal && policy.allows_spinner()),
            started_at: Instant::now(),
            last_live_paint: None,
            live_painted: false,
        }
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl<W: Write> TranscriptView<W> {
    /// The whole transcript at this surface's width.
    ///
    /// The planner decides the rows and the entry model's ANSI backend paints
    /// them, so the frame's spacing and wrapping are the ones the TUI's frame is
    /// planned from.
    pub(crate) fn rows(&self) -> Vec<String> {
        let now_millis = self.now_millis();
        let mut backend = TtyBackend::new(self.use_color).with_now_millis(now_millis);
        let entries = self.fold.entries();
        let plan = LayoutPlanner::plan(entries, self.width, &backend);
        for planned in &plan.entries {
            let Some(entry) = entries.get(planned.index) else {
                continue;
            };
            backend.render(entry, planned.rect, &self.theme);
        }
        backend.into_rows()
    }
}

// endregion: --- Accessors

// region:    --- UiRenderer

impl<W: Write> UiRenderer for TranscriptView<W> {
    fn draw(&mut self, input: RenderInput<'_>) {
        let RenderInput::Record(record) = input else {
            return;
        };
        self.fold.fold(record);
        if self.fold.running().is_some() {
            self.spinner.start();
        } else if self.spinner.is_active() {
            self.spinner.stop();
            self.clear_live_row();
        }
    }

    /// Paint the turn's frame. The turn is over, so the live row gives up the
    /// line and the transcript takes it: everything that folded ahead of this
    /// call lands here, in the order the run published it.
    fn flush(&mut self) {
        self.clear_live_row();
        let rows = self.rows();
        if !rows.is_empty() {
            let mut frame = rows.join("\n");
            frame.push('\n');
            let _ = self.writer.write_all(frame.as_bytes());
        }
        let _ = self.writer.flush();
    }

    fn tick(&mut self) {
        if !self.spinner.is_active() || !self.live_row_due() {
            return;
        }
        let Some(row) = self.live_row() else {
            return;
        };
        let _ = self.writer.write_all(b"\r\x1b[2K");
        let _ = self.writer.write_all(row.as_bytes());
        let _ = self.writer.flush();
        self.live_painted = true;
    }
}

// endregion: --- UiRenderer

// region:    --- Support

impl<W: Write> TranscriptView<W> {
    /// The one row this surface keeps live while a call runs: the running glyph
    /// and the call's own projection, through the same rows the frame draws.
    fn live_row(&self) -> Option<String> {
        let entry = self.fold.running()?;
        let now_millis = self.now_millis();
        Some(match entry {
            TranscriptEntry::Tool(tool) => format!(
                "{}{}",
                tool_head(ItemStatus::InProgress, now_millis),
                styled_line(
                    &tool_call_row(&tool.call, tool.display().is_some()),
                    self.use_color,
                    &self.theme
                )
            ),
            TranscriptEntry::Reasoning(reasoning) => format!(
                "[{}] {}",
                ItemStatus::InProgress.indicator_char(now_millis),
                styled_line(&reasoning_row(reasoning), self.use_color, &self.theme)
            ),
            // A compaction line carries no live row of its own: the sweep's own
            // rows are the task line and the summary it streams.
            TranscriptEntry::Task(_)
            | TranscriptEntry::Message(_)
            | TranscriptEntry::Notice(_)
            | TranscriptEntry::Banner(_) => return None,
        })
    }

    /// Give the terminal line back to whatever draws next.
    fn clear_live_row(&mut self) {
        if !self.live_painted {
            return;
        }
        self.live_painted = false;
        let _ = self.writer.write_all(b"\r\x1b[2K");
    }

    /// Whether the live row's repaint interval has come round.
    fn live_row_due(&mut self) -> bool {
        let now = Instant::now();
        match self.last_live_paint {
            Some(last) if now.duration_since(last) < LIVE_ROW_INTERVAL => false,
            _ => {
                self.last_live_paint = Some(now);
                true
            }
        }
    }

    /// The clock the running glyphs animate at.
    fn now_millis(&self) -> u128 {
        self.started_at.elapsed().as_millis()
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/transcript_view/compaction.rs"]
mod compaction_test;

#[cfg(test)]
#[path = "../../test/transcript_view/fold.rs"]
mod fold_test;

#[cfg(test)]
#[path = "../../test/transcript_view/support.rs"]
mod support;

#[cfg(test)]
#[path = "../../test/transcript_view/tool.rs"]
mod tool_test;

#[cfg(test)]
#[path = "../../test/transcript_view/view.rs"]
mod view_test;

// endregion: --- Tests

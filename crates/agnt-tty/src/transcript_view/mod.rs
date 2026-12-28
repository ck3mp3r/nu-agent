//! The TTY transcript view: one turn's records folded into the item list and
//! painted as text rows.
//!
//! This is the TUI's transcript, drawn as text: message blocks, one card per tool
//! call, the reasoning rail, and the spacing the manager's rules owe between them.
//! The fold is `TranscriptFold` and it owns the item list; this view owns the
//! terminal, the width, and the one plan the frame is.

// region:    --- Modules

mod fold;
mod tail;

pub(crate) use fold::TranscriptFold;
pub use tail::StreamedRows;
pub(crate) use tail::{TailEntry, live_rows};

// endregion: --- Modules

use std::io::Write;
use std::time::{Duration, Instant};

use agnt_render::catalog::LaneKind;
use agnt_render::transcript::entry::{FooterFacts, MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::render::RowContext;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{FramePlan, LayoutPlanner, Theme};

use crate::TtyBackend;
use crate::policy::UiPolicy;
use crate::renderer::{RenderInput, UiRenderer};
use crate::spinner::SpinnerState;
use crate::view::{RowInk, TtyView, headed_rows, row_head};

// region:    --- Types

/// The width a run without a terminal paints at: the TUI's own fallback, so a
/// piped run keeps the transcript a terminal of that width would have shown.
pub const DEFAULT_WIDTH: usize = 120;

/// How often the surface repaints its live row.
const LIVE_ROW_INTERVAL: Duration = Duration::from_millis(80);

/// One session's transcript, painting on `writer` when a frame is flushed.
///
/// The surface folds the records the session publishes and paints the whole frame
/// once per answer: entries land append-mostly, so no live redraw of the frame is
/// needed. The one row that stays live while a call runs is the running call,
/// which needs no plan: it owns the terminal line until the frame takes it.
///
/// Two writers use it. The single-turn run paints the frame on its terminal. The
/// interactive loop keeps one drawer for the session, paints the rows the drawer
/// answers, and leaves its writer empty.
#[derive(Debug)]
pub struct TranscriptView<W: Write> {
    writer: W,
    fold: TranscriptFold,
    theme: Theme,
    width: usize,
    use_color: bool,
    spinner: SpinnerState,
    started_at: Instant,
    last_live_paint: Option<Instant>,
    /// How many terminal rows the live row holds: only rows that were painted
    /// are cleared, so a piped run writes no cursor escape, and a call whose
    /// rail splits into a name row and a payload row gives both back.
    live_rows: usize,
    /// How many rows of the frame past the frontier were already handed out as
    /// finished. A row is answered once, so a surface that scrolls them never
    /// paints one twice.
    answered: usize,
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
            live_rows: 0,
            answered: 0,
        }
    }

    /// Hand the surface the directory the session runs in, as the mode read it.
    ///
    /// A call's arguments name paths relative to that directory, so the card a
    /// builtin's own arguments answer is planned there. The value is the mode
    /// boundary's: this surface never resolves one of its own.
    pub fn with_cwd(mut self, cwd: impl Into<std::path::PathBuf>) -> Self {
        self.fold = self.fold.with_cwd(cwd);
        self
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
    pub fn rows(&self) -> Vec<String> {
        let plan = self.plan();
        self.paint(&plan)
    }

    /// The rows this surface has not answered yet.
    ///
    /// The finished half is the frame's prefix past the frontier and past what
    /// an earlier call already answered — each row lands here once, in fold
    /// order. The open half is the plan's blocks the turn still owns: it is
    /// answered at every arrival, because the surface that keeps it live replaces
    /// it instead of appending it.
    ///
    /// The spacer rows the frame put above the first open entry belong to the
    /// finished half — the frontier is the entry's own first row — so a surface
    /// that draws the tail from these blocks keeps the frame's spacing.
    pub fn stream(&mut self) -> StreamedRows {
        let plan = self.plan();
        let rows = self.paint(&plan);
        let frontier = self.frontier(&plan, rows.len());
        let start = self.answered.min(frontier);
        let finished = rows.get(start..frontier).map(<[String]>::to_vec);
        let open = self.tail(&plan, frontier);
        self.answered = frontier;
        StreamedRows {
            finished: finished.unwrap_or_default(),
            open,
        }
    }

    /// Empty the drawer at a session boundary: the departed session's rows are no
    /// longer this surface's frame, and the next record opens a fresh one.
    pub(crate) fn reset(&mut self) {
        self.fold.reset();
        self.answered = 0;
    }

    /// Move this drawer's ink to the theme a switch applied.
    ///
    /// The rows planned after it are drawn in the ink the surface now paints, so a
    /// theme the user confirmed reaches the frame and not only the loop's own block.
    pub(crate) fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Every row this surface has not answered yet, at this width: the finished
    /// rows in fold order and the tail the plan placed under them.
    ///
    /// A turn that is over leaves no tail, so this is the frame's remainder — what
    /// a surface that already printed the earlier rows has left to print.
    pub fn pending_rows(&mut self) -> Vec<String> {
        let answer = self.stream();
        let mut rows = answer.finished;
        rows.extend(live_rows(
            &answer.open,
            self.width,
            self.use_color,
            &self.theme,
        ));
        rows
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
    ///
    /// The writer takes the whole frame, never the rows a stream already answered:
    /// a surface has one destination. A surface that answers rows is drawn by the
    /// host that asked for them, and its writer paints nothing.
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
        let Some(rows) = self.live_row() else {
            return;
        };
        self.erase_live_rows();
        let _ = self.writer.write_all(rows.join("\n").as_bytes());
        let _ = self.writer.flush();
        self.live_rows = rows.len();
    }

    fn stream(&mut self) -> Option<StreamedRows> {
        Some(TranscriptView::stream(self))
    }
}

// endregion: --- UiRenderer

// region:    --- Support

impl<W: Write> TranscriptView<W> {
    /// The frame's one plan, over the item list the fold holds at this width.
    ///
    /// One walk: every entry's rows, and the spacers the manager's rules owe
    /// between them and after the last one. Nothing else in this surface places a
    /// row.
    fn plan(&self) -> FramePlan {
        LayoutPlanner::plan(
            self.fold.manager(),
            &RowContext::new(self.width, false, self.now_millis()),
        )
    }

    /// The rows the plan's blocks paint, in frame order.
    fn paint(&self, plan: &FramePlan) -> Vec<String> {
        let mut backend = TtyBackend::new(self.use_color);
        plan.paint(&mut backend, &self.theme);
        backend.into_rows()
    }

    /// The plan's blocks a later record can still change: everything from the
    /// frontier on, boundary blocks included.
    ///
    /// A block that straddles the frontier travels with the rows below it dropped:
    /// the rows above it are final and an earlier answer already carried them, so
    /// the live half holds them once.
    fn tail(&self, plan: &FramePlan, frontier: usize) -> Vec<TailEntry> {
        plan.items
            .iter()
            .filter(|item| item.rect.end() > frontier)
            .map(|item| TailEntry {
                index: item.index,
                entry: item
                    .entry
                    .and_then(|_| self.fold.entry(item.index).cloned()),
                rows: item.rows[frontier.saturating_sub(item.rect.row)..].to_vec(),
            })
            .collect()
    }

    /// The row the frame's rows stop being final at.
    ///
    /// A row below it is final and is printed once; a row at or above it belongs to
    /// an entry the turn still owns and is answered again at the next arrival.
    ///
    /// A block a later record re-shapes whole — a call's card, a rail, the answer
    /// while its markdown ends inside an open table — closes no row, so the frontier
    /// stays at the block's own first row. A table opening under prose an earlier
    /// arrival already answered pins the frontier at that answer instead: the
    /// frontier never moves back, so no row is answered twice.
    fn frontier(&self, plan: &FramePlan, rows: usize) -> usize {
        let Some(index) = self.fold.frontier() else {
            return rows;
        };
        let Some(planned) = plan.entry(index) else {
            return rows;
        };
        if !self.fold.streams_last_row(index) {
            return planned.rect.row.min(rows).max(self.answered.min(rows));
        }
        (planned.rect.row + planned.rect.rows.saturating_sub(1)).min(rows)
    }

    /// The rows this surface keeps live while a call runs: the lane's own head
    /// and the running glyph, in front of the call's own projection — the same
    /// head and the same glyph the settled frame draws.
    fn live_row(&self) -> Option<Vec<String>> {
        let entry = self.fold.running()?;
        let now_millis = self.now_millis();
        let glyph = ItemStatus::InProgress.indicator_char(now_millis);
        Some(match entry {
            TranscriptEntry::Tool(tool) => headed_rows(
                &tool.call_rows(),
                LaneKind::Tool,
                glyph,
                ItemStatus::InProgress.hint(),
                self.use_color,
                &self.theme,
            ),
            TranscriptEntry::Reasoning(reasoning) => {
                let line = reasoning.call_row();
                let head = row_head(LaneKind::Reasoning, Some(glyph), false)
                    .with_glyph_hint(ItemStatus::InProgress.hint());
                vec![format!(
                    "{}{}",
                    line.styled_head(&head, self.use_color, &self.theme),
                    line.styled_line(self.use_color, &self.theme)
                )]
            }
            // A compaction line carries no live row of its own: the sweep's own
            // rows are the task line and the summary it streams.
            TranscriptEntry::Task(_)
            | TranscriptEntry::Message(_)
            | TranscriptEntry::Notice(_)
            | TranscriptEntry::Banner(_) => return None,
        })
    }

    /// Give the terminal lines back to whatever draws next.
    fn clear_live_row(&mut self) {
        if self.live_rows == 0 {
            return;
        }
        self.erase_live_rows();
    }

    /// Clear the terminal rows the live row holds, from the last one up, so the
    /// cursor lands on the first column of the row's own first line.
    fn erase_live_rows(&mut self) {
        let _ = self.writer.write_all(b"\r\x1b[2K");
        for _ in 1..self.live_rows {
            let _ = self.writer.write_all(b"\x1b[1A\r\x1b[2K");
        }
        self.live_rows = 0;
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

// region:    --- Functions

/// The columns a transcript row is planned at on a pane `columns` wide: the pane less
/// the shared side margin on both edges, and less the two columns the transcript keeps
/// clear on its right.
///
/// The TUI publishes the same number for a plugin's card, so a row planned at it cannot
/// fold inside the pane it is painted into.
pub fn content_columns(columns: u16) -> u16 {
    agnt_render::layout::pane_columns(columns).saturating_sub(2)
}

/// The rows one prompt's own block draws at `columns`, with no spacing around
/// it: the entry's rows alone.
///
/// A caller that composes prose into a larger block asks for these — the merged
/// queue stack is one block, not a list of frames — so the frame's spacing stays
/// with the frame that owes it.
pub(crate) fn prompt_block_rows(
    text: &str,
    columns: usize,
    use_color: bool,
    theme: &Theme,
    facts: &FooterFacts,
) -> Vec<String> {
    let width = columns.max(1);
    let ink = RowInk {
        theme,
        use_color,
        now_millis: 0,
    };
    prompt_entry(text, facts).rows(width, false, &ink)
}

/// The entry one user prompt folds to, carrying `facts` as the loop holds them.
fn prompt_entry(text: &str, facts: &FooterFacts) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: text.to_string(),
        timestamp_millis: facts.timestamp_millis,
        model: facts.model.clone(),
        agent: facts.agent.clone(),
    })
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/golden/replay.rs"]
mod replay_test;

#[cfg(test)]
#[path = "../../test/transcript_view/compaction.rs"]
mod compaction_test;

#[cfg(test)]
#[path = "../../test/transcript_view/fold.rs"]
mod fold_test;

#[cfg(test)]
#[path = "../../test/transcript_view/margins/boundary.rs"]
mod margins_boundary_test;

#[cfg(test)]
#[path = "../../test/transcript_view/margins/session.rs"]
mod margins_session_test;

#[cfg(test)]
#[path = "../../test/transcript_view/margins/support.rs"]
mod margins_support;

#[cfg(test)]
#[path = "../../test/transcript_view/prompt_echo.rs"]
mod prompt_echo_test;

#[cfg(test)]
#[path = "../../test/transcript_view/rail.rs"]
mod rail_test;

#[cfg(test)]
#[path = "../../test/transcript_view/stream.rs"]
mod stream_test;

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

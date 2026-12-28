//! and render bookkeeping, and exposes the operations the TUI event loop and
//! renderer invoke.

use std::time::{Duration, Instant};

use crate::interaction::cancel::CancelController;
use crate::rendering::{
    layout::INPUT_MIN_HEIGHT,
    theme::{TuiTheme, palette_value},
};
use crate::runtime::frame_timing::{ArmTiming, FrameKind, FrameTiming, StreamArmTiming};
use crate::runtime::render::RowCache;
use crate::runtime::render::clock_cells::PaintedFrame;
use crate::runtime::status::RepoBranchTracker;
use crate::state::AppState;
use crate::state::code_block::content_wrap_width;
use agnt_render::{LaneKind, ThemeName};
use agnt_runtime::plugin::{DisplayContext, PreviewRefresher};
use agnt_runtime::protocol::events::SessionRecord;

use clipboard::default_clipboard_target;

pub use clipboard::ClipboardMode;

// region:    --- Modules

mod branch;
mod clipboard;
mod insert_mode;
mod instrument;
mod key_paths;
mod lifecycle;
mod paint;
mod preview;
pub(crate) mod projections;
mod reducers;
mod render;
mod terminal;

// endregion: --- Modules

/// The runtime coordinator that owns the TUI application state and the render
/// bookkeeping for the interactive render loop.
#[derive(Debug)]
pub struct RuntimeCoordinator {
    pub(crate) state: AppState,
    pub(crate) cancel_controller: CancelController,
    pub(crate) input_height: u16,
    last_input_content_width: usize,
    side_pane_visible: Option<bool>,
    pub(crate) quit_requested: bool,
    pub(crate) fatal_error: Option<String>,
    /// When a blocked quit or fatal delivery gives up, armed on the first failed
    /// attempt and measured on the tokio clock. `None` means no delivery is
    /// waiting.
    pub(crate) quit_delivery_deadline: Option<tokio::time::Instant>,
    pub(crate) repo_branch_tracker: Option<RepoBranchTracker>,
    pub(crate) theme_name: ThemeName,
    pub(crate) theme: TuiTheme,
    /// The frame the loop owes the surface, and what that frame repaints.
    /// `None` means nothing is pending. A clock tick raises a `ClockCells`
    /// frame only when no frame is pending; a state change always raises a
    /// `Recomposed` one and never downgrades.
    pub(crate) pending_frame: Option<FrameKind>,
    /// The clock reading the current frame paints at. The loop samples it when
    /// it paints, so every region of one frame reads the same time.
    pub(crate) frame_clock_millis: u128,
    /// The last painted frame: its bytes and the cells a clock step repaints.
    /// A clock-only frame restores these bytes instead of composing them.
    pub(crate) last_painted: Option<PaintedFrame>,
    pub(crate) last_render_at: Instant,
    /// When a frame whose only cause is a transcript drag fold may paint, on the
    /// loop's clock. `None` when no drag frame is deferred, or another change has
    /// preempted the deferral.
    pub(crate) drag_frame_due: Option<tokio::time::Instant>,
    /// When the next autoscroll tick is due while a held pointer rests outside the
    /// transcript's rows, on the loop's clock. `None` while the pointer asks for
    /// none (Q15, Q18).
    pub(crate) autoscroll_due: Option<tokio::time::Instant>,
    /// Draft re-wraps the input path has paid for. An event that cannot write
    /// the draft must not move it.
    layout_recomputes: u64,
    /// The busy spinner's cadence step that last produced an animation frame.
    /// `None` means "not animating" — the next animated step renders at once.
    last_spinner_step: Option<u128>,
    /// What the loop's painting has cost so far. A frame's duration is the
    /// dominant latency source while the surface is busy, so the loop keeps the
    /// measurement where it paints.
    frame_timing: FrameTiming,
    /// What the loop's two fold arms have cost so far: the terminal arm folds
    /// keys, the stream arm folds bus records, and both block input while they
    /// run.
    arm_timing: ArmTiming,
    /// The stream arm's phase split and per-kind fold totals: the arm's single
    /// total cannot separate a slow fold from a descheduled loop.
    stream_arm_timing: StreamArmTiming,
    /// The rows each transcript entry painted last, so a busy-phase frame that
    /// changed nothing blits them instead of re-projecting every entry.
    pub(crate) row_cache: RowCache,
    pub(crate) textarea: ratatui_textarea::TextArea<'static>,
    /// Where the yank's copy goes: the pasteboard writer, injected so a test can
    /// substitute it, or the OSC 52 escape the environment selects. A fn pointer,
    /// not a trait object: the workspace bans dynamic dispatch, and the seam needs
    /// nothing but the text.
    clipboard_target: clipboard::ClipboardTarget,
    /// The copy the loop owes the pasteboard, running on the blocking pool. A
    /// pasteboard call is blocking OS IPC and must never run on the loop task.
    clipboard_copy: Option<tokio::task::JoinHandle<Result<(), String>>>,
    /// The session's display context: the width and palette a plugin's render
    /// reads. The surface is the only writer, on resize and on theme commit.
    pub(crate) display: DisplayContext,
    /// The session's preview refresh entry: the cards whose plugin tool opts
    /// into `redraw`, re-rendered by the plugin's own preview command.
    preview_refresher: PreviewRefresher,
    /// When an armed preview refresh is due, or `None` when none is armed. A
    /// resize pushes it out; a theme commit arms it for now.
    preview_refresh_due: Option<Instant>,
}

impl RuntimeCoordinator {
    const MIN_FRAME_INTERVAL: Duration = Duration::from_millis(16);

    /// How long one autoscroll tick carries a held pointer outside the transcript's
    /// edge: the speed is the rows a tick scrolls, not the cadence (Q17, Q20).
    pub(crate) const AUTOSCROLL_TICK: Duration = Duration::from_millis(30);

    /// How long a blocked quit or fatal delivery keeps retrying before the loop
    /// gives up: the orchestrator is wedged, so exiting is the only recovery.
    const QUIT_DELIVERY_GIVE_UP: Duration = Duration::from_secs(2);

    pub fn new(columns: u16, _rows: u16, side_pane_visible: Option<bool>) -> Self {
        Self::from_display(
            columns,
            _rows,
            side_pane_visible,
            DisplayContext::default(),
            PreviewRefresher::default(),
        )
    }

    /// The coordinator over the session's display context and preview refresh
    /// entry, which it holds and keeps current: the spawn width is published at
    /// construction, and every resize and theme commit after it.
    pub(crate) fn from_display(
        columns: u16,
        _rows: u16,
        side_pane_visible: Option<bool>,
        display: DisplayContext,
        preview_refresher: PreviewRefresher,
    ) -> Self {
        let theme_name = ThemeName::default();
        let theme = TuiTheme::from_palette(&theme_name.resolve());
        let (event_tx, _event_rx) = tokio::sync::mpsc::channel::<
            agnt_runtime::orchestrator::events::OrchestratorEvent,
        >(256);
        let side_margin = agnt_render::layout::pane_side_margin(columns);
        let last_input_content_width = columns.saturating_sub(2 * side_margin + 4) as usize;
        let mut coordinator = Self {
            state: AppState::new_with_sender(event_tx),
            cancel_controller: CancelController::default(),
            input_height: INPUT_MIN_HEIGHT,
            last_input_content_width,
            side_pane_visible,
            quit_requested: false,
            fatal_error: None,
            quit_delivery_deadline: None,
            repo_branch_tracker: None,
            theme_name,
            theme: theme.clone(),
            pending_frame: Some(FrameKind::Recomposed),
            frame_clock_millis: 0,
            last_painted: None,
            last_render_at: Instant::now() - Duration::from_millis(100),
            drag_frame_due: None,
            autoscroll_due: None,
            layout_recomputes: 0,
            last_spinner_step: None,
            frame_timing: FrameTiming::default(),
            arm_timing: ArmTiming::default(),
            stream_arm_timing: StreamArmTiming::default(),
            row_cache: RowCache::default(),
            textarea: Self::new_textarea(Vec::new()),
            clipboard_target: default_clipboard_target(),
            clipboard_copy: None,
            display,
            preview_refresher,
            preview_refresh_due: None,
        };
        coordinator.state.theme = theme;
        // The context starts at the width the frame paints tool bodies at, so a
        // plugin that renders before the first resize already knows its width.
        coordinator.publish_width(columns);
        coordinator.sync_transcript_viewport_lines_with_layout();
        coordinator
    }

    /// Publish the width a plugin's render is drawn at: the tool-entry body
    /// budget the transcript paints at in the frame a `columns`-wide terminal
    /// shows, not the terminal's columns.
    ///
    /// The transcript wraps an entry's body at that budget, so a card a plugin
    /// renders at the published width fills the pane instead of wrapping into
    /// extra visual rows.
    fn publish_width(&self, columns: u16) {
        let list_columns =
            paint::transcript_list_columns(columns, self.side_pane_visible.unwrap_or(false));
        let body_columns = content_wrap_width(
            usize::from(list_columns),
            false,
            LaneKind::Tool.prefix_width(),
        );
        self.display
            .set_width(u16::try_from(body_columns).unwrap_or(u16::MAX));
    }

    /// Build an input textarea with word-or-glyph soft wrap enabled.
    pub(crate) fn new_textarea(lines: Vec<String>) -> ratatui_textarea::TextArea<'static> {
        let mut textarea = ratatui_textarea::TextArea::new(lines);
        textarea.set_wrap_mode(ratatui_textarea::WrapMode::WordOrGlyph);
        textarea
    }

    /// Replace the input textarea. The crate's scroll state lives on the
    /// `TextArea` itself and starts at the top of the new content.
    pub(super) fn replace_textarea(&mut self, lines: Vec<String>) {
        self.textarea = Self::new_textarea(lines);
    }

    /// Restore a session's transcript-path state by folding the record log a
    /// reload decoded, exactly as a live turn's records fold.
    pub(crate) fn hydrate_transcript_from_records(
        &mut self,
        records: impl IntoIterator<Item = SessionRecord>,
    ) {
        self.state.replay_records(records);
    }

    /// Set the active theme by name, mirroring the `SwitchRequest::Theme` arm
    /// in `AppState::take_pending_events`: update the name, resolve the theme,
    /// sync `state.theme`, and publish the resolved palette to the session's
    /// display context.
    ///
    /// no height-index invalidation on theme switch — safe only while
    /// measurement is theme-blind, and it is: the index is rebuilt for a width or
    /// an expansion change, and a theme names no row's height.
    pub fn set_theme(&mut self, name: ThemeName) {
        self.theme_name = name;
        let palette = name.resolve();
        self.theme = TuiTheme::from_palette(&palette);
        self.state.theme = self.theme.clone();
        self.state.theme_name = name;
        self.display.set_palette(palette_value(&palette));
        // A theme commit changes every card a plugin renders, and nothing is
        // settling, so the re-render is armed for now.
        self.arm_preview_refresh(Instant::now());
        self.mark_render_needed();
    }

    /// Publish the palette of the theme the fold just committed.
    ///
    /// `AppState` owns the picker's commit: it writes the active name and the
    /// theme the frame paints with, so the surface reads the committed name here
    /// and publishes its palette through the one writer, [`Self::set_theme`]. A
    /// flush that moved no theme costs one comparison.
    pub(crate) fn publish_committed_theme(&mut self) {
        if self.theme_name != self.state.theme_name {
            self.set_theme(self.state.theme_name);
        }
    }

    /// The session's preview refresh entry: the cards whose plugin tool opts into
    /// `redraw`.
    pub(crate) fn preview_refresher(&self) -> PreviewRefresher {
        self.preview_refresher.clone()
    }

    pub(super) fn sync_transcript_viewport_lines_with_layout(&mut self) {
        // With ListState, viewport lines are managed by ratatui automatically
        // No manual tracking needed
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/cancel_fold.rs"]
mod cancel_fold_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/clipboard.rs"]
mod clipboard_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/test.rs"]
mod coordinator_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/theme_preview.rs"]
mod theme_preview_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/display_context.rs"]
mod display_context_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/frame_pacing.rs"]
mod frame_pacing_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/mouse_dismiss.rs"]
mod mouse_dismiss_test;

#[cfg(test)]
#[path = "../../../test/runtime/coordinator/preview_refresh.rs"]
mod preview_refresh_test;

// endregion: --- Tests

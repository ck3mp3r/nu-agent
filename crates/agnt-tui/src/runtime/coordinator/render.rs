//! The coordinator's frame policy: what raises a frame, and when the loop paints
//! one.

use std::time::Instant;

use super::RuntimeCoordinator;
use crate::rendering::theme::TuiTheme;
use crate::runtime::backend::FrameSync;
use crate::runtime::frame_timing::FrameKind;
use crate::runtime::render::frame::current_time_millis;
use crate::state::{PickerPayload, PickerRenderKind};
use agnt_render::ThemeName;

impl RuntimeCoordinator {
    /// Raise a full frame: the state changed, so every region is composed
    /// again. A pending clock-only frame never survives a state change, and a drag
    /// frame waiting on its deadline paints at once: this change outranks the
    /// deferral.
    pub(crate) fn mark_render_needed(&mut self) {
        self.pending_frame = Some(FrameKind::Recomposed);
        self.drag_frame_due = None;
    }

    /// Raise the frame a transcript drag fold changed the state for, paced to the
    /// frame interval.
    ///
    /// A mouse sweep reports a position per step, and a full recomposition per
    /// step outruns the surface's frame pacing. The frame composes from the state
    /// it finds when it paints, so the newest cursor row wins and every step's
    /// change is on the frame it paints; nothing is lost by waiting.
    ///
    /// A full frame another change already raised is never deferred: the drag
    /// rides it, and it paints on the pass that raised it. A clock-only frame is
    /// not such a frame — it repaints the clock cells alone and composes no
    /// state — so the drag upgrades it: the sweep's steps land on a frame or they
    /// land on none. The startup frame the coordinator is built with is a full
    /// one, and is ridden the same way.
    pub(crate) fn mark_drag_frame_needed(&mut self) {
        if self.drag_frame_due.is_none() && self.pending_frame == Some(FrameKind::Recomposed) {
            return;
        }
        self.pending_frame = Some(FrameKind::Recomposed);
        // The deadline anchors at the last paint, so the first step of a sweep
        // owns it and the steps behind it ride it: the sweep paints once per
        // interval however fast its steps arrive.
        let anchor = tokio::time::Instant::now()
            + Self::MIN_FRAME_INTERVAL.saturating_sub(self.last_render_at.elapsed());
        self.drag_frame_due = Some(match self.drag_frame_due {
            Some(armed) => armed.max(anchor),
            None => anchor,
        });
    }

    /// Arms, keeps, or stops the autoscroll timer for the pointer the gesture holds
    /// (Q15, Q18).
    ///
    /// A held pointer outside the transcript's rows arms one tick, anchored where it
    /// rests; a pointer back inside the pane, a release, or any fold that ends the
    /// gesture stops the timer. A timer already armed keeps its cadence, so a sweep
    /// that stays outside cannot push the next tick out.
    pub(crate) fn sync_autoscroll(&mut self) {
        if self.state.autoscroll_request().is_none() {
            self.autoscroll_due = None;
            return;
        }
        if self.autoscroll_due.is_none() {
            self.autoscroll_due = Some(tokio::time::Instant::now() + Self::AUTOSCROLL_TICK);
        }
    }

    /// Applies one autoscroll tick and arms the next while the held pointer stays
    /// outside the transcript's rows (Q17, Q20). Returns whether the scroll offset
    /// or the selection moved.
    pub(crate) fn apply_autoscroll_tick(&mut self) -> bool {
        if self.state.autoscroll_request().is_none() {
            self.autoscroll_due = None;
            return false;
        }
        let changed = self.state.apply_autoscroll();
        self.autoscroll_due = Some(tokio::time::Instant::now() + Self::AUTOSCROLL_TICK);
        changed
    }

    /// Raise a clock-only frame: the spinner step advanced and nothing else
    /// changed, so only the cells that read the frame clock are repainted. A
    /// frame already pending stays as it is — a recomposition covers the clock
    /// cells too, and a state change never downgrades to a repaint.
    ///
    /// The render-stats row carries the loop's own per-frame counters, so a
    /// visible row changes with every frame: it must be composed again, which
    /// makes the tick a full frame.
    pub(crate) fn mark_clock_tick(&mut self) {
        if self.state.render_stats_visible {
            self.mark_render_needed();
            return;
        }
        self.pending_frame = self.pending_frame.or(Some(FrameKind::ClockCells));
    }

    pub(crate) fn render_if_needed<B: ratatui::backend::Backend + FrameSync>(
        &mut self,
        live: &mut Option<&mut ratatui::Terminal<B>>,
    ) -> Result<(), String> {
        let Some(kind) = self.pending_frame else {
            return Ok(());
        };
        if !self.frame_may_paint(kind) {
            return Ok(());
        }
        self.pending_frame = None;
        self.drag_frame_due = None;
        self.last_render_at = Instant::now();
        self.theme = self.frame_theme();
        // One reading per frame: every region of the frame names the same time.
        self.frame_clock_millis = current_time_millis();
        match kind {
            FrameKind::Recomposed => self.render_frame(live),
            FrameKind::ClockCells => self.render_clock_frame(live),
        }
    }

    /// Compose the whole frame from the state, at the stored frame clock.
    pub(crate) fn render_frame<B: ratatui::backend::Backend + FrameSync>(
        &mut self,
        live: &mut Option<&mut ratatui::Terminal<B>>,
    ) -> Result<(), String> {
        self.paint(live, FrameKind::Recomposed)
    }

    /// Repaint the cells that read the frame clock over the last painted frame,
    /// at the stored frame clock.
    pub(crate) fn render_clock_frame<B: ratatui::backend::Backend + FrameSync>(
        &mut self,
        live: &mut Option<&mut ratatui::Terminal<B>>,
    ) -> Result<(), String> {
        self.paint(live, FrameKind::ClockCells)
    }

    // region:    --- Support

    /// Whether the pending frame may paint on this pass.
    ///
    /// A state change paints on the pass that marked it: the fold that raised it
    /// has already re-measured the entries it moved, so deferring it would deliver
    /// the whole window's reflow late. Two frames keep the frame interval instead:
    /// a clock-only frame, whose patch is cheap and is repainted on the next pass
    /// either way, and a frame raised only by a drag fold, which waits for the
    /// deadline the fold armed — the newest cursor row then paints once per
    /// interval, not once per step of the sweep.
    fn frame_may_paint(&self, kind: FrameKind) -> bool {
        match kind {
            FrameKind::Recomposed => self
                .drag_frame_due
                .is_none_or(|due| tokio::time::Instant::now() >= due),
            FrameKind::ClockCells => self.last_render_at.elapsed() >= Self::MIN_FRAME_INTERVAL,
        }
    }

    /// The theme this frame paints in: the highlighted theme while the theme
    /// picker is open, the active theme otherwise.
    ///
    /// The preview is derived here and nowhere else. The picker moves its own
    /// highlight, so the frame follows it on the next paint; nothing is written,
    /// which leaves the commit arm the only writer of the active theme and makes
    /// a picker that closes without commit fall back to it.
    fn frame_theme(&self) -> TuiTheme {
        match self.highlighted_theme_name() {
            Some(name) => TuiTheme::from_palette(&name.resolve()),
            None => self.state.theme.clone(),
        }
    }

    /// The theme the open picker's highlighted row names, when a theme picker is
    /// open on a row whose id parses as a theme.
    fn highlighted_theme_name(&self) -> Option<ThemeName> {
        if self.state.picker.render_kind() != Some(PickerRenderKind::Theme) {
            return None;
        }
        let option = self.state.picker.active_state()?.selected()?;
        match option.payload {
            PickerPayload::Theme => ThemeName::from_name(&option.id),
            _ => None,
        }
    }

    // endregion: --- Support
}

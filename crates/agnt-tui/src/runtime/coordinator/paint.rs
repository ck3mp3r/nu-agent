//! The coordinator's paint path: the frame kinds, the synchronized-output block,
//! the composed frame, the selection highlight, and the frame-sync error.

use super::RuntimeCoordinator;
use crate::rendering::chrome::{Chrome, ContainerBorder};
use crate::runtime::backend::FrameSync;
use crate::runtime::frame_timing::FrameKind;
use crate::runtime::layout::{STATS_BAND_ROWS, compute_bottom_box_height, compute_status_h};
use crate::runtime::panels::PERMISSION_CARD_ROWS;
use crate::runtime::render::bottom_box::stacked_messages_height;
use crate::runtime::render::clock_cells::{ClockCell, PaintedFrame};
use crate::runtime::render::transcript::PaintWindow;
use crate::runtime::status::status_right_content;
use crate::state::selection::CellSelection;
use crate::state::{PickerRenderKind, TranscriptStore};
use ratatui::layout::{Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};
use std::time::Instant;

impl RuntimeCoordinator {
    /// Apply the selection highlight to the buffer rows that host the selection's
    /// visual rows.
    ///
    /// The rows come from the same [`PaintWindow`] the paint used, so the
    /// highlight lands where the paint put those rows — the window's `top`
    /// padding included. The visible frame and the highlight cannot drift.
    pub(crate) fn apply_selection_highlight(
        buffer: &mut ratatui::buffer::Buffer,
        area: ratatui::layout::Rect,
        sel_start: usize,
        sel_end: usize,
        window: &PaintWindow<'_>,
        selection_style: ratatui::style::Style,
    ) {
        for vis_row in sel_start..=sel_end {
            if !window.contains(vis_row) {
                continue;
            }
            let Ok(buffer_row) = u16::try_from(window.buffer_row(vis_row)) else {
                continue;
            };
            let row_screen_y = area.y.saturating_add(buffer_row);
            for x in area.x..area.x + area.width {
                if let Some(cell) =
                    buffer.cell_mut(ratatui::layout::Position { x, y: row_screen_y })
                {
                    cell.set_style(selection_style);
                }
            }
        }
    }

    /// Apply the mouse selection's highlight cell by cell: on every plan row the
    /// selection touches, the columns it covers there, clipped to the transcript's
    /// column width and to the rows the [`PaintWindow`] shows.
    ///
    /// The rows come from the same window the paint used, so the highlight lands
    /// where the paint put them — the window's `top` padding included — and the
    /// chrome's own rows, which name no plan row, stay unpainted. The selection
    /// anchors on content and paints in every input mode (Q2, Q7).
    ///
    /// A covered row's head names no cell, so the highlight opens on the row's
    /// first content column — the store's recorded head columns — and a range that
    /// covers no content column paints nothing.
    pub(crate) fn apply_cell_selection_highlight(
        buffer: &mut ratatui::buffer::Buffer,
        area: ratatui::layout::Rect,
        selection: &CellSelection,
        store: &TranscriptStore,
        window: &PaintWindow<'_>,
        selection_style: ratatui::style::Style,
    ) {
        let (start, end) = selection.normalized_ends();
        let width = window.width.min(usize::from(area.width));
        let visible_last = window
            .first_row
            .saturating_add(window.height)
            .saturating_sub(1);
        let first = start.plan_row.max(window.first_row);
        let last = end.plan_row.min(visible_last);
        for row in first..=last {
            if !window.contains(row) {
                continue;
            }
            let Some((mut column_start, column_end)) = selection.columns_on_row(row, width) else {
                continue;
            };
            if let Some(head) = store.row_head_columns(row) {
                column_start = column_start.max(head);
            }
            if column_start > column_end {
                continue;
            }
            let Ok(buffer_row) = u16::try_from(window.buffer_row(row)) else {
                continue;
            };
            let y = area.y.saturating_add(buffer_row);
            let x_start = area
                .x
                .saturating_add(u16::try_from(column_start).unwrap_or(u16::MAX));
            let x_end = area
                .x
                .saturating_add(u16::try_from(column_end).unwrap_or(u16::MAX))
                .min(area.right().saturating_sub(1));
            for x in x_start..=x_end {
                if let Some(cell) = buffer.cell_mut(ratatui::layout::Position { x, y }) {
                    cell.set_style(selection_style);
                }
            }
        }
    }

    /// Paint the frame `kind` asks for, inside one synchronized-output block.
    ///
    /// Both kinds share the block's prologue and epilogue: the cursor shape and
    /// the block itself are frame-level writes, so they belong to the frame
    /// whichever way its body is painted.
    pub(super) fn paint<B: ratatui::backend::Backend + FrameSync>(
        &mut self,
        live: &mut Option<&mut ratatui::Terminal<B>>,
        kind: FrameKind,
    ) -> Result<(), String> {
        let Some(live) = live.as_mut() else {
            return Ok(());
        };
        let frame_started = Instant::now();
        let cursor_style = self.state.input.mode.cursor_style();

        // A synchronized-output block must never outlive its frame: the terminal
        // would keep buffering and stop repainting. So open the block, run every
        // phase, and only then report the first failure.
        let begin_sync = live.backend_mut().begin_sync().map_err(frame_sync_error);

        // Values the FnOnce draw closure smuggles back out: the bytes the frame
        // left on the surface, the resolved scroll offset, the cells a clock
        // step repaints, and whether this frame was the clock-only repaint.
        let mut painted_buffer: Option<ratatui::buffer::Buffer> = None;
        let mut rendered_scroll_offset: Option<usize> = None;
        let mut clock_cells: Vec<ClockCell> = Vec::new();
        let mut clock_only = false;

        let draw = live
            .draw(|frame| {
                clock_only = match kind {
                    FrameKind::ClockCells => self.repaint_clock_cells(frame),
                    FrameKind::Recomposed => false,
                };
                if !clock_only {
                    self.paint_recomposed(frame, &mut rendered_scroll_offset, &mut clock_cells);
                }
            })
            .map(|completed| painted_buffer = Some(completed.buffer.clone()))
            .map_err(|err| format!("TUI render failed: {err}"));
        let set_cursor_style = live
            .backend_mut()
            .set_cursor_style(cursor_style)
            .map_err(frame_sync_error);
        let end_sync = live.backend_mut().end_sync().map_err(frame_sync_error);

        begin_sync?;
        draw?;

        // Write back the resolved scroll offset so that scroll_offset always
        // reflects the actual rendered position. Without this, when following_tail is true
        // scroll_offset stays at 0 and the first scroll-up key jumps to the top.
        if let Some(offset) = rendered_scroll_offset {
            self.state.scroll.scroll_offset = offset;
        }

        // The snapshot a clock-only frame patches. Its clock cells stay when the
        // frame was one: the next step reads the same cells.
        if let Some(buffer) = painted_buffer {
            match self.last_painted.as_mut() {
                Some(painted) if clock_only => painted.replace_buffer(buffer),
                _ => self.last_painted = Some(PaintedFrame::new(buffer, clock_cells)),
            }
        }

        set_cursor_style?;
        end_sync?;
        let painted_kind = if clock_only {
            FrameKind::ClockCells
        } else {
            FrameKind::Recomposed
        };
        let frame_elapsed = frame_started.elapsed();
        if self
            .frame_timing
            .record_frame(frame_elapsed, painted_kind, self.frame_clock_millis)
        {
            let timing = self.frame_timing();
            log::warn!(
                "tui-frame-slow: frame paint took {} ms; {} of {} painted frames slow ({} recomposed, {} clock-only); {} input re-wraps; row cache: {} hits, {} misses, {} parked entries ({} rows), {} evicted, {} invalidations",
                timing.last_frame_millis(),
                timing.slow_frames(),
                timing.frames_painted(),
                timing.recomposed_frames(),
                timing.clock_frames(),
                self.layout_recomputes(),
                self.row_cache.hits(),
                self.row_cache.misses(),
                self.row_cache.parked_len(),
                self.row_cache.parked_rows(),
                self.row_cache.evicted_total(),
                self.row_cache.invalidations()
            );
        }
        Ok(())
    }

    /// Compose every region of the frame from the state, and collect the cells a
    /// clock step repaints.
    fn paint_recomposed(
        &mut self,
        frame: &mut ratatui::Frame,
        rendered_scroll_offset: &mut Option<usize>,
        clock_cells: &mut Vec<ClockCell>,
    ) {
        // Capture values needed inside the body (avoid borrowing self mutably)
        let transcript_following_tail = self.state.scroll.following_tail;
        let transcript_scroll_offset = self.state.scroll.scroll_offset;

        let area = frame.area();
        frame.render_widget(
            Block::default().style(Style::default().bg(self.theme.base)),
            area,
        );
        let has_side = self.side_pane_visible.unwrap_or(false);
        let horizontal = if has_side {
            Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(SIDE_PANE_MAIN_PERCENT),
                    Constraint::Percentage(100 - SIDE_PANE_MAIN_PERCENT),
                ])
                .split(area)
        } else {
            Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(100)])
                .split(area)
        };

        let main = horizontal[0];
        let side_margin = agnt_render::layout::pane_side_margin(main.width);
        let content_main = main.inner(Margin {
            vertical: 0,
            horizontal: side_margin,
        });
        self.last_input_content_width = content_main.width.saturating_sub(4) as usize;
        let available_inner_w = content_main.width.saturating_sub(2) as usize;
        let pre_right_width = {
            let rc = status_right_content(
                self.repo_branch(),
                self.repo_branch_tracker
                    .as_ref()
                    .and_then(|t| t.caller_cwd()),
                &self.theme,
            );
            rc.map(|line| {
                line.spans
                    .iter()
                    .map(|s| unicode_width::UnicodeWidthStr::width(s.content.as_ref()))
                    .sum::<usize>()
            })
            .unwrap_or(0)
        };
        let pre_left_width = {
            let probe = self
                .state
                .status_left_content(None, &self.theme, available_inner_w);
            probe
                .spans
                .iter()
                .map(|s| unicode_width::UnicodeWidthStr::width(s.content.as_ref()))
                .sum::<usize>()
        };
        let has_message = !self.state.status.message.status_line().is_empty();
        let status_h = compute_status_h(
            available_inner_w,
            pre_left_width,
            pre_right_width,
            has_message,
        );
        let stack_entries = self.state.queued_prompt_entries();
        let stack_h = stacked_messages_height(&stack_entries, available_inner_w);
        // The permission card paints its decision keys in the composer's box, so
        // the box claims that many rows while an ask is open.
        let input_h = if self.state.permission.has_prompt() {
            self.input_height.max(PERMISSION_CARD_ROWS)
        } else {
            self.input_height
        };
        let bottom_box_h = compute_bottom_box_height(
            stack_h,
            input_h,
            status_h,
            u16::from(self.state.render_stats_visible).saturating_mul(STATS_BAND_ROWS),
        );
        let vertical = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(0),
                Constraint::Fill(1),
                Constraint::Length(bottom_box_h),
            ])
            .split(content_main);
        // vertical[0]=unused [1]=transcript [2]=entire bottom box

        let transcript_content_area = vertical[1];
        self.state.scroll.transcript_area = transcript_content_area;
        let transcript_list_area = Rect {
            width: transcript_list_columns(area.width, has_side),
            ..transcript_content_area
        };

        if vertical[1].height > 0 {
            clock_cells.extend(self.render_transcript_pane(
                frame,
                transcript_content_area,
                transcript_list_area,
                transcript_following_tail,
                transcript_scroll_offset,
                rendered_scroll_offset,
            ));
        }

        let now_millis = self.frame_clock_millis;
        clock_cells.extend(self.render_bottom_box(
            frame,
            vertical[2],
            &stack_entries,
            stack_h,
            input_h,
            now_millis,
        ));

        if has_side {
            let side = horizontal[1];
            let pane_style = Style::default().fg(self.theme.row_assistant.fg.unwrap_or_default());
            // The pane's foreground covers the whole rect, border included,
            // so paint it before the chrome lays the rules down.
            frame.render_widget(Block::default().style(pane_style), side);
            let side_inner = Chrome::default()
                .with_border(ContainerBorder::Plain)
                .with_title("Events")
                .draw(frame, side);
            frame.render_widget(
                Paragraph::new(Line::from("Events pane reserved")).style(pane_style),
                side_inner,
            );
        }

        match self.state.picker.render_kind() {
            Some(PickerRenderKind::CommandPalette) => {
                let hit = self.render_command_palette(frame, transcript_content_area);
                self.state.picker.set_table_hit(hit);
            }
            Some(PickerRenderKind::Model) => {
                let hit = self.render_model_picker(frame, transcript_content_area);
                self.state.picker.set_table_hit(hit);
            }
            Some(PickerRenderKind::ModelLevel) => {
                let hit = self.render_model_level_picker(frame, transcript_content_area);
                self.state.picker.set_table_hit(hit);
            }
            Some(PickerRenderKind::Agent) => {
                let hit = self.render_agent_picker(frame, transcript_content_area);
                self.state.picker.set_table_hit(hit);
            }
            Some(PickerRenderKind::Session) => {
                let hit = self.render_session_picker(frame, transcript_content_area);
                self.state.picker.set_table_hit(hit);
            }
            Some(PickerRenderKind::Theme) => {
                let hit = self.render_theme_picker(frame, transcript_content_area);
                self.state.picker.set_table_hit(hit);
            }
            Some(PickerRenderKind::InlineSlash) | None => self.state.picker.set_table_hit(None),
        }

        if self.state.info_panel.is_some() {
            self.render_info_panel(frame, transcript_content_area);
        }

        if self.state.quit_confirm_popup_open() {
            self.render_quit_confirm(frame, transcript_content_area);
        }
    }
}

// region:    --- Frame Geometry

/// The main pane's share of the frame width when the side pane is visible.
const SIDE_PANE_MAIN_PERCENT: u16 = 70;

/// The columns the transcript's entry list occupies on a `columns`-wide
/// terminal, with the side pane visible when `has_side`.
///
/// The frame splits 70/30 when the side pane is visible and takes the whole
/// width otherwise, insets the main pane by the shared pane margin on both edges
/// when it is wide enough for the margin, and insets the transcript list by one
/// column an edge. The paint path sizes the list with it, and the width the
/// surface publishes to a plugin is derived from the same number, so a card a
/// plugin renders at the published width cannot fold inside the pane.
pub(super) fn transcript_list_columns(columns: u16, has_side: bool) -> u16 {
    let main = if has_side {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(SIDE_PANE_MAIN_PERCENT),
                Constraint::Percentage(100 - SIDE_PANE_MAIN_PERCENT),
            ])
            .split(Rect::new(0, 0, columns, 1))[0]
            .width
    } else {
        columns
    };
    agnt_render::layout::pane_columns(main).saturating_sub(2)
}

// endregion: --- Frame Geometry

/// Map a frame-control write failure to the render path's error string.
fn frame_sync_error(err: std::io::Error) -> String {
    format!("TUI frame sync failed: {err}")
}

//! The ratatui backend: one buffer, one encoder over the planned rows.
//!
//! The families emit their rows once, in `agnt_render`; this backend turns each
//! row into cells — the lane's gutter, the status cell, the row's spans and the
//! row's own background — so the pane paints the same stream the drawer writes
//! and differs only in the target. The gutter wears the ink its head names, never
//! one this encoder picked. It also owns the buffer: one reset per rect and one
//! blit per frame, and no shape of its own.

use agnt_render::transcript::ir::{RowSurface, StyleHint};
use agnt_render::transcript::render::RowIR;
use agnt_render::{Color, PlannedItem, RowRect, Theme, TranscriptBackend};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::PaintCtx;
use super::text::{RowPaint, diff_tint_bg, hint_style, paint_row};
use crate::view::TuiView;

// region:    --- Types

/// The ratatui rendering backend. Row rects are absolute frame rows, so the
/// buffer is the frame-sized surface the pane blits.
#[derive(Debug)]
pub struct RatatuiBackend {
    buffer: Buffer,
    now_millis: u128,
}

// endregion: --- Types

// region:    --- Constructors

impl RatatuiBackend {
    /// A backend over a blank `width` x `height` buffer.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            buffer: Buffer::empty(Rect::new(0, 0, width, height)),
            now_millis: 0,
        }
    }

    /// The painted surface.
    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// Set the frame's clock reading for the status spinner.
    pub fn set_now_millis(&mut self, now_millis: u128) {
        self.now_millis = now_millis;
    }
}

// endregion: --- Constructors

// region:    --- TranscriptBackend

impl TranscriptBackend for RatatuiBackend {
    /// Encode one planned item's rows into the buffer at its rect: one reset per
    /// rect, then each row into its own cells.
    fn paint_item(&mut self, planned: &PlannedItem, theme: &Theme) {
        let Some(area) = planned.rect.frame_area() else {
            return;
        };
        reset_area(&mut self.buffer, area);
        let ctx = PaintCtx {
            theme,
            now_millis: self.now_millis,
        };
        let mut y = area.y;
        for row in planned.rows.iter().take(planned.rect.rows) {
            if y >= area.bottom() {
                break;
            }
            encode_row(&mut self.buffer, y, planned.rect.width, row, ctx);
            y = y.saturating_add(1);
        }
    }
}

// endregion: --- TranscriptBackend

// region:    --- Support

/// Paint one row of the shared stream into cells: the lane's gutter, the status
/// cell, the row's spans and the row's own background, in that order over the
/// full width.
///
/// A row that names no lane is a spacer: it paints its background and no word,
/// so the same call serves a family's rows and the frame's between-entry rows.
pub(crate) fn encode_row(buf: &mut Buffer, y: u16, width: usize, row: &RowIR, ctx: PaintCtx<'_>) {
    let base = row.base_ink(ctx.theme);
    let marker = row.head.marker_style(ctx.theme, base);
    let gutter = row.head.gutter();
    let hint = row.head.glyph_hint.clone().unwrap_or(StyleHint::Normal);
    let leading = row.head.leading();
    let leading =
        (!leading.is_empty()).then_some((leading.as_str(), hint_style(&hint, base, ctx.theme)));
    let bg = diff_tint_bg(row.line.diff_tint.as_ref(), ctx.theme)
        .or_else(|| surface_bg(row.line.surface, ctx.theme));
    paint_row(
        buf,
        y,
        width,
        &RowPaint {
            gutter: Some((&gutter, marker)),
            leading,
            spans: &row.line.spans,
            base,
            bg,
        },
        ctx.theme,
    );
}

/// The background a row's surface paints: the theme slot the row names, or
/// `None` for the pane's own background.
fn surface_bg(surface: Option<RowSurface>, theme: &Theme) -> Option<Color> {
    surface.map(|surface| match surface {
        RowSurface::User => theme.user_surface,
        RowSurface::Code => theme.code_surface,
    })
}

/// Blank every cell of `area`, so a shorter re-render leaves no stale cells.
fn reset_area(buf: &mut Buffer, area: Rect) {
    let bottom = area.bottom().min(buf.area.bottom());
    let right = area.right().min(buf.area.right());
    for y in area.y..bottom {
        for x in area.left()..right {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.reset();
            }
        }
    }
}

// endregion: --- Support

// region:    --- TuiView

impl TuiView for RowRect {
    /// The frame area for a row rect, or `None` when the rect paints nothing.
    fn frame_area(&self) -> Option<Rect> {
        if self.rows == 0 || self.width == 0 {
            return None;
        }
        Some(Rect::new(
            0,
            u16::try_from(self.row).unwrap_or(u16::MAX),
            u16::try_from(self.width).unwrap_or(u16::MAX),
            u16::try_from(self.rows).unwrap_or(u16::MAX),
        ))
    }
}

// endregion: --- TuiView

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/widgets/backend/support.rs"]
mod support;

// endregion: --- Tests

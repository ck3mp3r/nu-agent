//! The backend's own text primitives: painting one IR row into the buffer.
//!
//! These belong to the TUI backend, not to a cross-backend helper layer: the
//! family row encoder composes them, and the styles they resolve come from the
//! backend-neutral theme, so every row paints through one vocabulary.

use agnt_render::transcript::ir::{DiffTint, Span, SpanInk, StyleHint};
use agnt_render::{Color, Theme};
use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};

// region:    --- Types

/// One row to paint: the lane gutter, an optional leading cell (the status
/// indicator), the content spans, and the row's full-width background.
pub(crate) struct RowPaint<'a> {
    pub gutter: Option<(&'a str, Style)>,
    pub leading: Option<(&'a str, Style)>,
    pub spans: &'a [Span],
    /// Base ink for the spans that inherit their lane.
    pub base: Color,
    /// Full-width row background, when the row paints a surface.
    pub bg: Option<Color>,
}

// endregion: --- Types

// region:    --- Paint

/// Paint one visual row at `y`, starting at the buffer's left edge. The row's
/// background covers `width` columns; the gutter and the spans paint over it.
/// Cells outside the buffer are skipped.
pub(crate) fn paint_row(buf: &mut Buffer, y: u16, width: usize, row: &RowPaint<'_>, theme: &Theme) {
    if y >= buf.area.bottom() || width == 0 {
        return;
    }
    let right = buf.area.right();
    let x_end = u16::try_from(width).unwrap_or(u16::MAX).min(right);

    if let Some(bg) = row.bg {
        let bg = theme_color(bg);
        for x in buf.area.left()..x_end {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_bg(bg);
            }
        }
    }

    let mut x = buf.area.left();
    if let Some((gutter, style)) = row.gutter {
        x = put_text(buf, x, y, x_end, gutter, style);
    }
    if let Some((leading, style)) = row.leading {
        x = put_text(buf, x, y, x_end, leading, style);
    }
    for span in row.spans {
        if x >= x_end {
            break;
        }
        let mut style = hint_style(&span.hint, row.base, theme);
        if let Some(bg) = row.bg {
            style = style.bg(theme_color(bg));
        }
        x = put_text(buf, x, y, x_end, &span.text, style);
    }
}

// endregion: --- Paint

// region:    --- Style

/// The single `StyleHint` resolution for this backend: the ink the render layer
/// answers for the role, with `base` — the row's lane ink — standing in for the
/// roles that inherit it. Every markdown, diff, and status hint resolves onto its
/// own semantic surface: the bright success and error colors carry the diff
/// glyphs, the diff *backgrounds* are row surfaces only, and the markdown palette
/// rides [`agnt_render::Markdown`]. This function translates; it decides nothing
/// the other surfaces could decide differently.
pub(crate) fn hint_style(hint: &StyleHint, base: Color, theme: &Theme) -> Style {
    ink_style(hint.ink(theme, base))
}

/// The backend's translation of one resolved ink: its slot as a terminal colour
/// and its modifiers as the terminal's own.
fn ink_style(ink: SpanInk) -> Style {
    let mut style = fg(ink.fg);
    if ink.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if ink.dim {
        style = style.add_modifier(Modifier::DIM);
    }
    if ink.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if ink.underline {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    style
}

/// A foreground style from a backend-neutral color.
pub(crate) fn fg(color: Color) -> Style {
    Style::default().fg(theme_color(color))
}

/// A backend-neutral color as a terminal color.
pub(crate) fn theme_color(color: Color) -> ratatui::style::Color {
    ratatui::style::Color::Rgb(color.r, color.g, color.b)
}

/// The row background for a line-level diff tint. A context line keeps the
/// surrounding surface; the add and remove tints are surfaces of their own.
pub(crate) fn diff_tint_bg(tint: Option<&DiffTint>, theme: &Theme) -> Option<Color> {
    match tint {
        Some(DiffTint::Add) => Some(theme.diff_add_bg),
        Some(DiffTint::Remove) => Some(theme.diff_remove_bg),
        Some(DiffTint::Context) | None => None,
    }
}

// endregion: --- Style

// region:    --- Support

/// Write `text` from `x` up to `x_end`, returning the column after the last
/// glyph. Wide graphemes reserve their trailing cell.
fn put_text(buf: &mut Buffer, x: u16, y: u16, x_end: u16, text: &str, style: Style) -> u16 {
    if x >= x_end || text.is_empty() {
        return x;
    }
    let (next_x, _) = buf.set_stringn(x, y, text, usize::from(x_end - x), style);
    next_x
}

// endregion: --- Support

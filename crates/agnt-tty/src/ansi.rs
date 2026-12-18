use agnt_render::catalog::RowHead;
use agnt_render::transcript::ir::{ContentLine, DiffTint, RowSurface, Span, SpanInk, StyleHint};
use agnt_render::transcript::markdown::rendered_line_to_plain_text;
use agnt_render::{Color, Theme};
use unicode_width::UnicodeWidthStr;

use crate::view::TtyView;

// region:    --- Styles

/// The truecolor SGR escape the ink this hint resolves to paints, with
/// `background` behind the text.
///
/// The role's colour is not this surface's to choose: `StyleHint::ink` answers
/// the theme slot and the modifiers, and this impl only turns that answer into
/// an escape. The background is the row's: a diff row carries its line-level
/// tint, a row on a named surface carries that surface's slot, and every other
/// row carries the pane's own `base` — the arm's default, so no row is left on
/// the terminal's unknown background. The background rides in the same escape as
/// each span's own foreground, so the band survives the per-span reset and the
/// span keeps the syntax color the hint names.
///
/// A hint resolved with no lane in hand — a chrome row's own text — inherits the
/// pane's body ink, which is the ink such a row sits in.
impl TtyView for StyleHint {
    fn style(
        &self,
        text: &str,
        theme: &Theme,
        use_color: bool,
        background: Option<Color>,
    ) -> String {
        if !use_color {
            return text.to_string();
        }
        let background = Some(background.unwrap_or(theme.base));
        paint(text, self.ink(theme, theme.text), background)
    }
}

// endregion: --- Styles

// region:    --- Row painter

/// The styler this surface puts on a content line: the line's own spans decide
/// each row's paint, so the line paints itself.
impl TtyView for ContentLine {
    /// The row's background: the diff tint a body row carries, else the surface
    /// the row sits on, else none — the pane's own background, which the style
    /// arm fills in. A tint wins over the surface, which is the pane's own order:
    /// a diff body row paints its band over the code region it sits on, while a
    /// context row keeps the surface.
    fn background(&self, theme: &Theme) -> Option<Color> {
        match &self.diff_tint {
            Some(DiffTint::Add) => Some(theme.diff_add_bg),
            Some(DiffTint::Remove) => Some(theme.diff_remove_bg),
            Some(DiffTint::Context) | None => self.surface.map(|surface| match surface {
                RowSurface::User => theme.user_surface,
                RowSurface::Code => theme.code_surface,
            }),
        }
    }

    /// The row's head over the line's background: the gutter and the status
    /// cell are cells of the row, so they carry the surface its content does.
    /// Each column group keeps the hint the head's compositor gave it.
    fn styled_head(&self, head: &RowHead, use_color: bool, theme: &Theme) -> String {
        let mut line = ContentLine::from_spans(head.spans());
        line.diff_tint.clone_from(&self.diff_tint);
        line.surface = self.surface;
        line.styled_line(use_color, theme)
    }

    /// One row of this line, `width` columns wide: `head`'s cells, the line's
    /// spans, and the cells past its text.
    ///
    /// A line arrives here as one visual row — the family stream wraps a record
    /// before any surface paints it — so the row is the line's whole text. The TUI
    /// paints a row's background across the whole row and its gutter, its spans and
    /// the blank cells past them over it, so a row's surface reaches its own last
    /// column. The same three groups are painted here, in that order and each in one
    /// escape, which leaves no cell of the row to the terminal's own default.
    ///
    /// `base` is the ink the row's lane gives the roles that inherit it — the one
    /// fact a row carries beyond its own spans, and the fact the encoder hands to
    /// every span whose role takes its ink from the lane.
    fn styled_row(
        &self,
        head: &RowHead,
        width: usize,
        use_color: bool,
        theme: &Theme,
        base: Color,
    ) -> String {
        let head_text = head.text();
        let mut cells = UnicodeWidthStr::width(head_text.as_str());
        let mut spans = head.spans();
        for span in &self.spans {
            cells += UnicodeWidthStr::width(span.text.as_str());
            spans.push(span.clone());
        }
        let background = self.background(theme);
        let mut painted = styled_spans(&spans, use_color, theme, background, base);
        // The cells past the row's text are the row's own: with no word on them
        // they still carry the background it sits on, and no ink of their own.
        // With colors off there are no cells to paint, and the row stays the text
        // it says.
        if use_color && cells < width {
            painted.push_str(&blank(
                width - cells,
                Some(background.unwrap_or(theme.base)),
            ));
        }
        painted
    }

    /// The line's spans painted as a single row, never wrapped. The
    /// record-driven renderer writes to a stream whose column width it cannot
    /// know, so it hands the line over whole and leaves the wrap to the
    /// terminal — the one wrap the terminal performs at its own true width.
    ///
    /// A line handed over whole names no lane, so the roles that inherit their
    /// lane take the pane's body ink.
    fn styled_line(&self, use_color: bool, theme: &Theme) -> String {
        let text = rendered_line_to_plain_text(self);
        let background = self.background(theme);
        styled_slice(&self.spans, 0, text.len(), use_color, theme, background)
    }
}

/// The styled text covering byte range `[start, end)` of the joined span text,
/// each span's own foreground over `background`.
fn styled_slice(
    spans: &[Span],
    start: usize,
    end: usize,
    use_color: bool,
    theme: &Theme,
    background: Option<Color>,
) -> String {
    styled_spans(
        &slice_spans(spans, start, end),
        use_color,
        theme,
        background,
        theme.text,
    )
}

/// The spans covering byte range `[start, end)` of the joined span text.
///
/// A range that opens or closes inside a span cuts that span, and a span the
/// range leaves out is dropped, so the result joins to the range's own text.
fn slice_spans(spans: &[Span], start: usize, end: usize) -> Vec<Span> {
    let mut sliced = Vec::with_capacity(spans.len());
    let mut offset = 0usize;
    for span in spans {
        let span_start = offset;
        let span_end = offset + span.text.len();
        offset = span_end;
        let from = start.max(span_start);
        let to = end.min(span_end);
        if from >= to {
            continue;
        }
        sliced.push(Span::new(
            span.text[from - span_start..to - span_start].to_string(),
            span.hint.clone(),
        ));
    }
    sliced
}

/// The whole of `spans` painted as one row: each span in the ink its role
/// resolves to, over `background`, one escape per span. `base` is the ink the
/// roles that inherit their lane take.
fn styled_spans(
    spans: &[Span],
    use_color: bool,
    theme: &Theme,
    background: Option<Color>,
    base: Color,
) -> String {
    if !use_color {
        return spans.iter().map(|span| span.text.clone()).collect();
    }
    // A row that names no surface sits on the pane, so the base fills in: no
    // cell of the row is left to the terminal's unknown background.
    let background = Some(background.unwrap_or(theme.base));
    spans
        .iter()
        .map(|span| paint(&span.text, span.hint.ink(theme, base), background))
        .collect()
}

// endregion: --- Row painter

// region:    --- Support

/// The escape painting `text` in `ink` over `background`: the ink's modifier
/// codes in order, then its foreground run and the background run.
fn paint(text: &str, ink: SpanInk, background: Option<Color>) -> String {
    let mut attrs = Vec::new();
    if ink.bold {
        attrs.push("1");
    }
    if ink.dim {
        attrs.push("2");
    }
    if ink.italic {
        attrs.push("3");
    }
    if ink.underline {
        attrs.push("4");
    }
    sgr(text, &attrs.join(";"), Some(ink.fg), background)
}

/// `cells` blank cells of `background`, with no foreground: the row's reserved
/// cells are the surface's, and no glyph stands on them to wear an ink.
fn blank(cells: usize, background: Option<Color>) -> String {
    sgr(&" ".repeat(cells), "", None, background)
}

/// The escape wrapping `text`: the `attrs` codes in order, then the `fg`
/// foreground run and the `bg` background run, closed by a reset. A span with no
/// cell to paint is the text alone; a row that reserves cells paints them as
/// spaces, so its surface reaches the drawer.
fn sgr(text: &str, attrs: &str, fg: Option<Color>, bg: Option<Color>) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut codes: Vec<String> = Vec::new();
    if !attrs.is_empty() {
        codes.push(attrs.to_string());
    }
    if let Some(color) = fg {
        codes.push(format!("38;2;{};{};{}", color.r, color.g, color.b));
    }
    if let Some(color) = bg {
        codes.push(format!("48;2;{};{};{}", color.r, color.g, color.b));
    }
    if codes.is_empty() {
        return text.to_string();
    }
    format!("\x1b[{}m{text}\x1b[0m", codes.join(";"))
}

// endregion: --- Support

#[cfg(test)]
#[path = "../test/ansi.rs"]
mod ansi_test;

#[cfg(test)]
#[path = "../test/ansi_surfaces.rs"]
mod ansi_surfaces_test;

#[cfg(test)]
#[path = "../test/ansi_support.rs"]
mod ansi_support;

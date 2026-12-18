//! One row's head: the columns a lane reserves ahead of the row's content.
//!
//! The one datum both surfaces draw: the TUI applies it into its buffer as a
//! styled gutter and a leading status cell, the TTY into its text row. Neither
//! surface decides what a row's head says, and neither decides what it wears —
//! the compositor emits the hint each column group carries.

use crate::transcript::ir::{Span, StyleHint};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowHead {
    /// Columns the head shifts right by, so a centered row centers its head
    /// together with its content. Zero on every lane that does not center.
    pub indent: usize,
    /// The cursor slot: two columns on a lane that reserves one, empty otherwise.
    pub slot: &'static str,
    /// The marker slot: the lane's marker, or its continuation marker.
    pub marker: &'static str,
    /// The status glyph the row draws after the gutter, when it draws one.
    pub glyph: Option<&'static str>,
    /// The hint the gutter wears: the lane's own accent, dimmed so the rail reads
    /// as chrome. One answer for both surfaces, so neither keeps a dim of its own.
    pub marker_hint: StyleHint,
    /// The hint the status glyph wears, when the row draws one: the accent of
    /// the status it marks.
    pub glyph_hint: Option<StyleHint>,
}

impl RowHead {
    /// The head of a row that reserves nothing: a blank row of a block paints
    /// its surface and no gutter, so it opens on no column of its own.
    ///
    /// A surface composing such a row — a chrome block's closing blank, say — reads
    /// it here rather than spelling the empty columns itself.
    pub const fn none() -> Self {
        Self {
            indent: 0,
            slot: "",
            marker: "",
            glyph: None,
            marker_hint: StyleHint::Normal,
            glyph_hint: None,
        }
    }

    /// The head's text without the status glyph: the indent, the cursor slot and
    /// the marker.
    pub fn gutter(&self) -> String {
        format!("{}{}{}", " ".repeat(self.indent), self.slot, self.marker)
    }

    /// The status cell the head draws after the gutter: the glyph and the space
    /// that separates it from the content, or nothing when the row carries no
    /// status.
    pub fn leading(&self) -> String {
        self.glyph
            .map_or_else(String::new, |glyph| format!("{glyph} "))
    }

    /// The head as one run of text: the gutter and the status cell.
    pub fn text(&self) -> String {
        format!("{}{}", self.gutter(), self.leading())
    }

    /// The head as the spans that paint it: the gutter in the lane's own accent
    /// and the status cell in the status's, over the row's background.
    ///
    /// The gutter is one span — the indent, the cursor slot and the marker
    /// together — because it is one rail: a surface paints it in one ink, so the
    /// slot's blank columns cannot wear a different ink from the glyph beside
    /// them.
    ///
    /// The spans join to [`RowHead::text`], so a plain surface that paints them
    /// writes the bytes it wrote before.
    pub fn spans(&self) -> Vec<Span> {
        let mut spans = Vec::with_capacity(3);
        let gutter = format!("{}{}{}", " ".repeat(self.indent), self.slot, self.marker);
        if !gutter.is_empty() {
            spans.push(Span::new(gutter, self.marker_hint.clone()));
        }
        if let Some(glyph) = self.glyph {
            let hint = self.glyph_hint.clone().unwrap_or(StyleHint::Normal);
            spans.push(Span::new(glyph.to_string(), hint));
            spans.push(Span::normal(" ".to_string()));
        }
        spans
    }

    /// This head with the hint its status glyph wears: the accent of the mark
    /// the glyph stands for.
    pub fn with_glyph_hint(self, hint: StyleHint) -> Self {
        Self {
            glyph_hint: Some(hint),
            ..self
        }
    }
}

// endregion: --- Types

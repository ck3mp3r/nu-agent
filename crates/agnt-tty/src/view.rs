//! The TTY drawer: how this surface turns a datum into rows.
//!
//! One trait carries every row, head and label this surface prints, implemented
//! for the data types it draws. A datum answers the methods it draws, and the
//! ones it does not draw answer the value that says "this datum carries none of
//! that": no decoration, no line, no word, no status. The receiver is a
//! concrete type at every call site, so the dispatch stays static, and no free
//! function matches another type's fields to build one of this surface's rows.
//!
//! Each impl lives beside the words it owns: the painter's in [`crate::ansi`],
//! the entry families' in [`crate::renderer::entries`], the label vocabulary in
//! [`crate::renderer::rows::labels`], and the loop's fact blocks in
//! [`crate::tty_loop::blocks`].

use agnt_render::Color;
use agnt_render::Theme;
use agnt_render::catalog::{LaneKind, LaneLine, RowHead};
use agnt_render::transcript::ir::{ContentLine, StyleHint};
use agnt_render::transcript::renderer::ItemStatus;

use crate::tty_loop::LoopPaint;

// region:    --- Functions

/// The head a lane's row opens with, as the catalog composes it: the one datum
/// this surface draws into text and the pane draws into cells.
pub(crate) fn row_head(lane: LaneKind, glyph: Option<&'static str>, continuation: bool) -> RowHead {
    LaneLine::new(lane).head(glyph, continuation)
}

/// The rows a surface draws for `lines` on one lane: the lane's head carrying
/// `glyph` and its hint on the first row, and the lane's continuation head on
/// every row after it, each painted in the surface's own ink.
///
/// The payload row a split call rail carries therefore opens in the status
/// glyph's column, because the lane's continuation head is the only indent this
/// surface adds.
pub(crate) fn headed_rows(
    lines: &[ContentLine],
    lane: LaneKind,
    glyph: &'static str,
    hint: StyleHint,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let lane_line = LaneLine::new(lane);
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let head = if index == 0 {
                lane_line
                    .head(Some(glyph), false)
                    .with_glyph_hint(hint.clone())
            } else {
                lane_line.head(None, true)
            };
            format!(
                "{}{}",
                line.styled_head(&head, use_color, theme),
                line.styled_line(use_color, theme)
            )
        })
        .collect()
}

// endregion: --- Functions

// region:    --- Types

/// The ink a row is painted with: the surface's own colour decision and theme,
/// and the clock its status glyphs animate at.
///
/// A row is painted with data no record carries — a theme the mode resolved and
/// a clock the surface counts — so the drawer hands it in with the entry it
/// names, and no family resolves one of its own.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RowInk<'a> {
    pub(crate) theme: &'a Theme,
    pub(crate) use_color: bool,
    pub(crate) now_millis: u128,
}

/// The rows this surface draws, as methods on the data types it draws them
/// from.
///
/// A record carries data; the word, the glyph and the row are the surface's, so
/// they are the surface's one drawer trait. Every implementer is a foreign type
/// — the render layer's `ContentLine`, `StyleHint`, `ReasoningEntry`,
/// `TranscriptEntry`, `ItemStatus`, and the kernel's `ToolCall`, `ToolStatus`,
/// `CompactionSource`, `ToolErrorKind`, `AutoResolution`, `ToolSource` — so the
/// trait is the orphan-legal seam, and the concrete receiver keeps the dispatch
/// static.
pub(crate) trait TtyView {
    /// This datum's rows at `width`, painted with `ink`: each as wide as the
    /// surface, opened with the head the datum composes for itself.
    ///
    /// `expanded` is the surface's selection state for the rail this datum
    /// names — the one fact a row set reads beyond the record, because whether a
    /// rail is open is the surface's state and never the entry's. The one that
    /// draws no rows of its own answers none.
    fn rows(&self, _width: usize, _expanded: bool, _ink: &RowInk<'_>) -> Vec<String> {
        Vec::new()
    }

    /// One row of this datum, `width` columns wide: `head`'s cells, the row's
    /// spans, and the cells past its text.
    ///
    /// A row is as wide as the surface that paints it, not as wide as its words, so
    /// the one that draws a row owns its trailing cells too. `base` is the ink the
    /// row's lane gives the roles that inherit it. The one that draws no row of its
    /// own answers none.
    fn styled_row(
        &self,
        _head: &RowHead,
        _width: usize,
        _use_color: bool,
        _theme: &Theme,
        _base: Color,
    ) -> String {
        String::new()
    }

    /// This datum's spans painted as a single row, never wrapped: for a stream
    /// whose column width the surface cannot know, which leaves the wrap to the
    /// terminal.
    fn styled_line(&self, _use_color: bool, _theme: &Theme) -> String {
        String::new()
    }

    /// `text` painted in this datum's style, with `background` behind it. The one
    /// that carries no style of its own answers the text unchanged.
    fn style(
        &self,
        text: &str,
        _theme: &Theme,
        _use_color: bool,
        _background: Option<Color>,
    ) -> String {
        text.to_string()
    }

    /// The background this datum paints behind its rows: the surface it names,
    /// resolved to this surface's theme slot. `None` means the pane's own
    /// background, which the style arm fills in.
    fn background(&self, _theme: &Theme) -> Option<Color> {
        None
    }

    /// The row's head painted over this datum's background: a head is the row's
    /// own leading cells, so it carries the surface the row's content carries.
    /// The one that paints no background leaves its head as it is.
    fn styled_head(&self, head: &RowHead, _use_color: bool, _theme: &Theme) -> String {
        head.text()
    }

    /// The word this surface prints for the datum: what a record's enum says in a
    /// terminal. The record carries the enum and the row carries the words, and
    /// the words are this crate's to choose.
    fn label(&self) -> &'static str {
        ""
    }

    /// The PRICE cell's text this datum draws in a picker, or the empty cell when it
    /// carries no money. A datum that is not a price answers nothing.
    fn price_cell(&self) -> String {
        String::new()
    }

    /// The status this datum settles as on the surface. A datum that carries no
    /// status of its own answers [`ItemStatus::Unknown`].
    fn status(&self) -> ItemStatus {
        ItemStatus::Unknown
    }

    /// This datum's panel rows: the table a slash command opened, cut to the `width` it
    /// paints at, with the row the highlight covers marked and the highlighted entry's
    /// details under the table.
    ///
    /// `filter` is the text the rows are narrowed by — the drawer prints it in the head
    /// where the panel's controls line stands — and `selected` is the highlight as an
    /// index among the rows the filter leaves, so a table marks exactly the row a press
    /// would apply. `paint` carries the ink the loop draws its own rows in — the theme and
    /// whether the surface may colour at all — so a block that says what state something
    /// is in wears that state's colour and no second palette. A datum that paints no panel
    /// answers no row.
    fn panel_rows(
        &self,
        _filter: &str,
        _selected: Option<usize>,
        _width: usize,
        _paint: &LoopPaint,
    ) -> Vec<String> {
        Vec::new()
    }
}

// endregion: --- Types

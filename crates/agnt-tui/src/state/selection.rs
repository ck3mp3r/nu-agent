//! Transcript selection state: the keyboard's row selection, the mouse's cell
//! selection, and the row-cell geometry a pointer resolves against.
//!
//! The two selections are one at a time (Q6) and own different granularities: the
//! keyboard's Visual mode selects whole rows and is unchanged in this pass (Q4),
//! while the mouse selects cells anchored to content (Q1, Q7).

use agnt_render::transcript::render::RowIR;
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;
use ratatui::style::Style;

// region:    --- TranscriptSelection

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranscriptSelection {
    anchor: usize,
    cursor: usize,
}

impl TranscriptSelection {
    /// Starts a selection at the provided visual row.
    pub fn new(current_row: usize) -> Self {
        Self {
            anchor: current_row,
            cursor: current_row,
        }
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set_cursor(&mut self, cursor: usize) {
        self.cursor = cursor;
    }

    pub fn move_cursor_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_cursor_down(&mut self, max_row: usize) {
        self.cursor = self.cursor.saturating_add(1).min(max_row);
    }

    pub fn move_cursor_to_top(&mut self) {
        self.cursor = 0;
    }

    pub fn move_cursor_to_bottom(&mut self, max_row: usize) {
        self.cursor = max_row;
    }

    /// Returns normalized inclusive bounds where start <= end (visual rows).
    pub fn normalized_range(&self) -> (usize, usize) {
        (self.anchor.min(self.cursor), self.anchor.max(self.cursor))
    }
}

// endregion: --- TranscriptSelection

// region:    --- CellSelection

/// One transcript cell named by its content: the entry's stable identity, the plan
/// row the cell sits on, and the cell column within that row.
///
/// The plan row is absolute, so scrolling never moves a cell, and a record that
/// streams in appends below every row already planned. Cap eviction moves a
/// survivor up, and the selection clears in that same fold pass (Q7), so no cell
/// is silently renamed by another entry's content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CellAnchor {
    pub(crate) entry_id: u64,
    pub(crate) plan_row: usize,
    pub(crate) column: usize,
}

/// The mouse's selection: the anchored cell the press landed on and the cell the
/// pointer has reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CellSelection {
    pub(crate) anchor: CellAnchor,
    pub(crate) cursor: CellAnchor,
}

impl CellSelection {
    /// Starts a selection over the columns `start..end` of the hit's row.
    pub(crate) fn over(hit: &CellHit, start: usize, end: usize) -> Self {
        Self {
            anchor: hit.anchor_at(start),
            cursor: hit.anchor_at(end.saturating_sub(1)),
        }
    }

    /// Moves the selection's moving end to the cell the pointer reached.
    pub(crate) fn set_cursor(&mut self, cursor: CellAnchor) {
        self.cursor = cursor;
    }

    /// The two ends in reading order: the plan row decides first, then the column.
    pub(crate) fn normalized_ends(&self) -> (CellAnchor, CellAnchor) {
        let anchor = (self.anchor.plan_row, self.anchor.column);
        let cursor = (self.cursor.plan_row, self.cursor.column);
        if anchor <= cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        }
    }

    /// The columns the selection covers on plan row `row`, inclusive, clipped to
    /// `width` columns: the first and the last row of the selection are partial, and
    /// the rows between them span the row. `None` for a row the selection does not
    /// touch, and for a row of no width.
    pub(crate) fn columns_on_row(&self, row: usize, width: usize) -> Option<(usize, usize)> {
        let last_column = width.checked_sub(1)?;
        let (start, end) = self.normalized_ends();
        if row < start.plan_row || row > end.plan_row {
            return None;
        }
        let first = if row == start.plan_row {
            start.column
        } else {
            0
        };
        let last = if row == end.plan_row {
            end.column
        } else {
            last_column
        };
        let first = first.min(last_column);
        let last = last.min(last_column);
        (first <= last).then_some((first, last))
    }
}

// endregion: --- CellSelection

// region:    --- CellHit

/// What one terminal point in the transcript names, as the pane's last frame
/// placed it: the entry the cell belongs to, the plan row, the cell column, and
/// the cells of that row for the unit a press resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellHit {
    /// The entry the cell belongs to, as an index into the store's entries.
    pub(crate) entry: usize,
    /// The entry's stable identity: an anchor keeps this, never the index.
    pub(crate) entry_id: u64,
    /// The plan row the cell sits on.
    pub(crate) plan_row: usize,
    /// The cell column, with a wide grapheme's covered column resolved to its
    /// anchor.
    pub(crate) column: usize,
    cells: RowCells,
}

impl CellHit {
    pub(crate) fn new(
        entry: usize,
        entry_id: u64,
        plan_row: usize,
        column: usize,
        cells: RowCells,
    ) -> Self {
        Self {
            entry,
            entry_id,
            plan_row,
            column,
            cells,
        }
    }

    /// The anchor of the cell at `column` on the hit's row.
    pub(crate) fn anchor_at(&self, column: usize) -> CellAnchor {
        CellAnchor {
            entry_id: self.entry_id,
            plan_row: self.plan_row,
            column: self.cells.anchor_column(column),
        }
    }

    /// The columns the unit under the hit covers: the single cell for a press, the
    /// run for a word, and the whole row for a line. Every range names content
    /// columns: the hit's own column resolves through the row's head first.
    pub(crate) fn unit_range(&self, unit: CellUnit) -> (usize, usize) {
        let column = self.cells.anchor_column(self.column);
        match unit {
            CellUnit::Cell => (column, column.saturating_add(1)),
            CellUnit::Word => self.cells.double_click_range(column),
            CellUnit::Row => self.cells.row_range(),
        }
    }
}

/// The granularity a gesture resolves to (Q1): a drag selects the cell under the
/// pointer, a double click the run that cell belongs to, a triple click the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellUnit {
    Cell,
    Word,
    Row,
}

impl CellUnit {
    /// The unit a gesture of `presses` presses selects: one press the cell, two the
    /// word or blank run (Q19, Q22), three the row.
    pub(crate) fn of_presses(presses: u8) -> Self {
        match presses {
            0 | 1 => Self::Cell,
            2 => Self::Word,
            _ => Self::Row,
        }
    }
}

// endregion: --- CellHit

// region:    --- RowCells

/// One column of a transcript row: the base symbol painted there and the column
/// that glyph anchors at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RowCell {
    symbol: char,
    anchor: usize,
}

/// One transcript row's cells as the pane paints them: one entry per terminal
/// column, with the columns the row's head reserves ahead of its content.
///
/// The row is laid out by the same call the pane's encoder makes — ratatui's
/// `Buffer::set_stringn`, which sizes each extended grapheme cluster — so a wide
/// or presentation-sequence glyph anchors on its first column and every column it
/// covers names that anchor, and a pointer anywhere on the glyph resolves to the
/// same cell (Q1). The row's head — the lane's gutter and the status cell — names
/// no cell of its own: a pointer, a unit range, or a run that reaches it resolves
/// at the content's first column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowCells {
    cells: Vec<RowCell>,
    gutter_columns: usize,
}

impl RowCells {
    // region:    --- Constructors

    /// A row that paints nothing: `width` blank cells.
    pub(crate) fn blank(width: usize) -> Self {
        Self {
            cells: (0..width)
                .map(|column| RowCell {
                    symbol: ' ',
                    anchor: column,
                })
                .collect(),
            gutter_columns: 0,
        }
    }

    /// The cells of one painted row: the lane's head first, then the row's spans,
    /// each written the way the pane's encoder writes it.
    pub(crate) fn from_row(row: &RowIR, width: usize) -> Self {
        let mut cells = Self::blank(width);
        if width == 0 {
            return cells;
        }
        let mut buffer =
            Buffer::empty(Rect::new(0, 0, u16::try_from(width).unwrap_or(u16::MAX), 1));
        let mut column = 0;
        for text in [row.head.gutter(), row.head.leading()] {
            column = write(&mut buffer, column, &text);
        }
        cells.gutter_columns = column;
        for span in &row.line.spans {
            column = write(&mut buffer, column, &span.text);
        }
        cells.read(&buffer);
        cells
    }

    // endregion: --- Constructors

    // region:    --- Geometry

    /// The anchor column of the cell at `column`: the column itself, or the column
    /// of the wide grapheme covering it. A column the row's head reserves resolves
    /// to the row's first content column, and a head that covers the whole row to
    /// the row's last cell. A column past the row's right edge clamps to the row's
    /// last cell.
    pub(crate) fn anchor_column(&self, column: usize) -> usize {
        let column = column.max(self.content_start());
        match self.cells.get(column) {
            Some(cell) => cell.anchor,
            None => self.cells.last().map_or(column, |cell| cell.anchor),
        }
    }

    /// The columns the word run under `column` covers (Q19): alphanumeric plus
    /// `_ - . / @ : ~ ? & = % + #`. `None` for a cell that carries no word
    /// character.
    pub(crate) fn word_range(&self, column: usize) -> Option<(usize, usize)> {
        self.run(column, Self::is_word)
    }

    /// The columns the blank run under `column` covers (Q22): any whitespace
    /// around the cell. `None` for a cell that carries a character, and for a
    /// column of the row's head.
    pub(crate) fn blank_range(&self, column: usize) -> Option<(usize, usize)> {
        self.run(column, Self::is_blank)
    }

    /// Every content column the row paints: a triple click's selection.
    pub(crate) fn row_range(&self) -> (usize, usize) {
        (self.content_start(), self.cells.len())
    }

    /// The columns a double click on `column` selects: the word run under a word
    /// cell, the blank run under a whitespace cell (Q22), and the one cell under a
    /// character that is neither. A column of the row's head selects the row's
    /// first content cell.
    pub(crate) fn double_click_range(&self, column: usize) -> (usize, usize) {
        self.word_range(column)
            .or_else(|| self.blank_range(column))
            .unwrap_or_else(|| {
                let at = column
                    .max(self.content_start())
                    .min(self.cells.len().saturating_sub(1));
                (at, at.saturating_add(1))
            })
    }

    // endregion: --- Geometry

    // region:    --- Support

    /// Whether the cell at `column` carries a word character.
    fn is_word(&self, column: usize) -> bool {
        self.symbol(column).is_some_and(is_word_char)
    }

    /// Whether the cell at `column` is blank: a whitespace character.
    fn is_blank(&self, column: usize) -> bool {
        self.symbol(column).is_some_and(char::is_whitespace)
    }

    /// The row's first content column: the columns the head reserves name no cell,
    /// so every geometry answer opens here. A head that covers the whole row
    /// leaves the row's last cell.
    fn content_start(&self) -> usize {
        self.gutter_columns.min(self.cells.len().saturating_sub(1))
    }

    fn symbol(&self, column: usize) -> Option<char> {
        self.cells.get(column).map(|cell| cell.symbol)
    }

    /// The maximal run of cells `member` accepts around `column`, as a half-open
    /// column range. `None` when the cell at `column` is no member, and for a
    /// column of the row's head: a run stops at the content's first column.
    fn run(&self, column: usize, member: impl Fn(&Self, usize) -> bool) -> Option<(usize, usize)> {
        let floor = self.content_start();
        if column < floor || column >= self.cells.len() || !member(self, column) {
            return None;
        }
        let mut start = column;
        while start > floor && member(self, start - 1) {
            start -= 1;
        }
        let mut end = column.saturating_add(1);
        while end < self.cells.len() && member(self, end) {
            end += 1;
        }
        Some((start, end))
    }

    /// Read the painted row back into cells: an anchor cell carries its glyph and
    /// spans the columns that glyph is wide, and every column of that span names the
    /// anchor's column. The cell the glyph starts on, its base symbol, decides the
    /// cell's word and blank class.
    fn read(&mut self, buffer: &Buffer) {
        let mut column = 0;
        while column < self.cells.len() {
            let Ok(x) = u16::try_from(column) else {
                break;
            };
            let Some(cell) = buffer.cell((x, 0)) else {
                break;
            };
            let glyph = cell.symbol();
            let symbol = glyph.chars().next().unwrap_or(' ');
            let span = usize::from(glyph.cell_width()).max(1);
            let end = column.saturating_add(span).min(self.cells.len());
            for cell in self.cells.iter_mut().take(end).skip(column) {
                *cell = RowCell {
                    symbol,
                    anchor: column,
                };
            }
            column = end;
        }
    }

    // endregion: --- Support
}

/// Write `text` at `column` into the row's buffer, the way the encoder writes one
/// piece of a row: ratatui sizes every extended grapheme cluster and clips what no
/// longer fits the row's right edge. Returns the column after the last glyph.
fn write(buffer: &mut Buffer, column: usize, text: &str) -> usize {
    let Ok(x) = u16::try_from(column) else {
        return column;
    };
    let (next, _) = buffer.set_stringn(x, 0, text, usize::MAX, Style::default());
    usize::from(next)
}

/// Whether a cell carries a word character: the kitty word set, alphanumeric plus
/// `_ - . / @ : ~ ? & = % + #` (Q19).
fn is_word_char(symbol: char) -> bool {
    symbol.is_alphanumeric()
        || matches!(
            symbol,
            '_' | '-' | '.' | '/' | '@' | ':' | '~' | '?' | '&' | '=' | '%' | '+' | '#'
        )
}

// endregion: --- RowCells

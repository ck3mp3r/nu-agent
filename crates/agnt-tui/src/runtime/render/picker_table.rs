//! The picker table.
//!
//! The scroll surface paints every picker's table: it resolves the window, clips
//! the rows and paints the bar. This module owns what the surface paints — the
//! styled header row, the column spacing, the selection symbol, the focused
//! row's style — and the click map of the rows it painted. A picker arm supplies
//! its header labels, its rows, the column layout it resolves, and the index it
//! highlights.
//!
//! The section rows come from this module too. The options carry their section
//! as data, and `rows_with_sections` derives one head row per contiguous run of
//! the same key from the FILTERED options. Heads are never stored as items, so a
//! section whose options the query filtered out loses its head with them.
//!
//! The section heads are the only rows that paint the `picker_section_header`
//! style. They sit flush-left in the table's first column; the child rows carry
//! their own indent, which reads as one hierarchy step under the head.

use agnt_kernel::ActiveModel;
use agnt_render::catalog::{SectionRow, sectioned};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Rect},
    widgets::{Cell, Row, StatefulWidget, Table, TableState},
};

use crate::{
    rendering::theme::TuiTheme,
    runtime::panels::PICKER_HIGHLIGHT_SYMBOL,
    state::{PickerOption, PickerPayload, PickerTableHit},
    view::TuiView,
};

// region:    --- Types

/// A picker table's column layout: the constraints the table solver resolves and
/// the spacing between the columns. Each picker arm owns its own layout, so the
/// table takes the pair as one value.
pub(crate) struct PickerTableLayout<'a> {
    pub columns: &'a [Constraint],
    pub spacing: u16,
}

/// A picker table's rows with their derived section heads, the option each row
/// selects, plus the row index that holds the selection.
pub(super) struct SectionedRows {
    pub rows: Vec<Row<'static>>,
    /// The table row of the selected option. `None` when the picker has no
    /// options; an out-of-range selection falls back to the first data row.
    pub selected: Option<usize>,
    /// One entry per table row, in paint order: the option index the row
    /// selects, or `None` for a section head row.
    pub row_options: Vec<Option<usize>>,
}

// endregion: --- Types

// region:    --- Support

/// A section band row: the label on a single cell in the picker's
/// section-header style, flush-left in the table's first column.
pub(super) fn section_header_row(label: &str, theme: &TuiTheme) -> Row<'static> {
    Row::new(vec![Cell::from(label.to_string())]).style(theme.picker_section_header)
}

/// A row of `cells` empty cells: what an arm paints for an option whose payload
/// it does not enumerate. The row keeps the table's row count, and so the
/// selection index, and claims no content.
pub(super) fn blank_picker_row(cells: usize) -> Row<'static> {
    Row::new(vec![Cell::from(""); cells])
}

impl SectionedRows {
    /// Walk the FILTERED options through the shared section walk and build the table
    /// rows: a head row at every section transition, then the arm's own row for the
    /// option. `row_of` maps an option to its cells; `head_label_of` labels the option
    /// that opens a section, so an arm can derive the label at render time (the
    /// session days read Today/Yesterday off the clock). The returned selection index
    /// accounts for the heads the walk inserted.
    pub(super) fn sectioned(
        options: &[PickerOption],
        selection: usize,
        theme: &TuiTheme,
        row_of: impl Fn(&PickerOption) -> Row<'static>,
        head_label_of: impl Fn(&PickerOption) -> String,
    ) -> Self {
        let walk = sectioned(
            options,
            selection,
            |option| option.section.as_deref(),
            head_label_of,
            |option| option,
        );
        let selected = walk.selected_or_first();
        let mut next_option = 0usize;
        let row_options = walk
            .rows
            .iter()
            .map(|row| match row {
                SectionRow::Head(_) => None,
                SectionRow::Row(_) => {
                    let index = next_option;
                    next_option += 1;
                    Some(index)
                }
            })
            .collect();
        let rows = walk
            .rows
            .into_iter()
            .map(|row| match row {
                SectionRow::Head(label) => section_header_row(&label, theme),
                SectionRow::Row(option) => row_of(option),
            })
            .collect();
        Self {
            selected,
            rows,
            row_options,
        }
    }
}

/// The picker table painter: one styled table painted into `buf` within `area`.
/// Header cells arrive unstyled; the painter owns the header style, the column
/// spacing, the selection symbol, and the focus style. Returns the index of the
/// first row the table painted: it scrolls to keep the selection in view, and
/// the caller's click map needs to know where that window opened.
///
/// The scroll surface's table path is the only caller: every picker paints its
/// table through `ScrollSurface`, so the bar column and the row set the table
/// clips to are the surface's business and the table's styling stays in one
/// place.
pub(super) fn paint_picker_table(
    buf: &mut Buffer,
    area: Rect,
    header: Row<'static>,
    rows: Vec<Row<'static>>,
    layout: PickerTableLayout<'_>,
    selected: Option<usize>,
    theme: &TuiTheme,
) -> usize {
    let table = Table::new(rows, layout.columns)
        .header(header.style(theme.subtle_meta))
        .column_spacing(layout.spacing)
        .highlight_symbol(PICKER_HIGHLIGHT_SYMBOL)
        .row_highlight_style(theme.focus);
    let mut table_state = TableState::default();
    table_state.select(selected);
    table.render(area, buf, &mut table_state);
    table_state.offset()
}

/// The click map of the table just painted in `table_area`: its body rows (the
/// header row excluded) with, per painted row, the option that row selects.
/// `row_options` holds one entry per table row in paint order and `offset` is
/// the first row the table painted.
pub(super) fn picker_table_hit(
    table_area: Rect,
    offset: usize,
    row_options: &[Option<usize>],
) -> PickerTableHit {
    let body = Rect {
        x: table_area.x,
        y: table_area.y.saturating_add(1),
        width: table_area.width,
        height: table_area.height.saturating_sub(1),
    };
    let options = row_options
        .iter()
        .skip(offset)
        .take(usize::from(body.height))
        .copied()
        .collect();
    PickerTableHit { body, options }
}

// endregion: --- Support

// region:    --- TuiView

impl TuiView for [PickerOption] {
    /// The head rows the walk emits for these options: one per contiguous run of
    /// the same section key. A picker that needs the count before it renders (the
    /// session picker's overflow cue) reads it here; the walk uses the same
    /// predicate, so the count and the emitted heads cannot disagree.
    fn section_head_count(&self) -> usize {
        agnt_render::catalog::section_head_count(self, |option| option.section.as_deref())
    }

    /// The row of these options confirming `active`, else the first row.
    ///
    /// The match runs on the data the rows carry: a `none` level is a word like
    /// any other, and a model whose active level the row no longer lists falls back
    /// to Default.
    fn level_selection(&self, active: &ActiveModel) -> usize {
        self.iter()
            .position(|option| match &option.payload {
                PickerPayload::ModelLevel { model, level } => {
                    model == &active.model && level == &active.level
                }
                _ => false,
            })
            .unwrap_or(0)
    }
}

// endregion: --- TuiView

//! The panel tables' placement arithmetic: the columns a paint width resolves, the
//! row a cell list composes, and the rows a details pane paints.
//!
//! The column floors are the TUI's table constraints, restated here because this
//! crate carries no terminal library: a `Min` floor and a fixed `Length`, per
//! table. What this module does with them is this surface's rule — a row never
//! reaches past the paint width, so a table that cannot hold a column drops it
//! instead of clipping the row.

use agnt_render::catalog::panel::MCP_DETAILS_CUT_MARKER;

use crate::tty_loop::paint::display_width;
use crate::tty_loop::view::support::{ellipsize, fit, wrap_width};

// region:    --- Types

/// The cells one row spends on the gap between two columns.
pub(super) const COLUMN_SPACING: usize = 1;

/// The marker in front of a table's highlighted row, and the blanks in front of the
/// rest: the selection column the TUI's tables carve out before their data columns.
pub(super) const HIGHLIGHT: &str = "\u{276f} ";
pub(super) const PLAIN: &str = "  ";

/// The cells a row spends on its marker.
pub(super) const MARKER_WIDTH: usize = 2;

/// The rows a panel's details pane claims at its tallest rung: the TUI's ladder
/// caps there, and a block has no pane to grow into, so the cap is the head-cut's
/// budget.
pub(super) const DETAILS_MAX_ROWS: usize = 6;

/// The cells one row of a panel table draws: the name column's resolved width,
/// the fixed middle column when the paint width still holds it, and the last
/// column's resolved width.
///
/// The plan is the row's shape: a drawer reads which cells it holds and composes
/// exactly those, so a table that drops a column draws no half of one.
pub(super) struct RowPlan {
    pub name: usize,
    pub middle: Option<usize>,
    pub last: Option<usize>,
}

// endregion: --- Types

// region:    --- Functions

impl RowPlan {
    /// The full three-column table, or the two-column one the paint width allows:
    /// `name_min` is the name column's floor, `middle` the middle column's fixed
    /// length, and `last` the last column's resolved width.
    ///
    /// A two-column plan drops the middle column before the last one, because the
    /// last column names the state a reader scans for.
    pub(super) fn resolve(
        width: usize,
        name_min: usize,
        middle: usize,
        last: usize,
    ) -> Option<Self> {
        let gaps = 2 * COLUMN_SPACING;
        if let Some(name) = width
            .checked_sub(middle + last + gaps)
            .filter(|name| *name >= name_min)
        {
            return Some(Self {
                name,
                middle: Some(middle),
                last: Some(last),
            });
        }
        width
            .checked_sub(last + COLUMN_SPACING)
            .filter(|name| *name >= name_min)
            .map(|name| Self {
                name,
                middle: None,
                last: Some(last),
            })
    }

    /// The name alone, for a paint width too narrow to hold the last column.
    pub(super) fn name_only(width: usize) -> Self {
        Self {
            name: width,
            middle: None,
            last: None,
        }
    }
}

/// A cell cut to `width` display columns and padded to them: the column the table
/// solver would give it.
pub(super) fn cell(text: &str, width: usize) -> String {
    fit(&ellipsize(text, width), width)
}

/// One row's cells joined by the column gap.
pub(super) fn padded(cells: &[String]) -> String {
    cells.join(&" ".repeat(COLUMN_SPACING))
}

/// One row's cells joined by the column gap, its trailing blanks cut.
pub(super) fn row(cells: &[String]) -> String {
    padded(cells).trim_end().to_string()
}

/// One row under the marker its table's selection column carries.
pub(super) fn marked(row: &str, marker: &str) -> String {
    format!("{marker}{row}")
}

/// A panel's head row: its label and the controls line it carries, or — while a filter
/// narrows the table — the query line the panels open with, the swap the panel's own
/// title row makes.
pub(super) fn head(label: &str, controls: &str, filter: &str, width: usize) -> String {
    if !filter.is_empty() {
        return ellipsize(&format!("Query: {filter}"), width);
    }
    ellipsize(&format!("{label} ({controls})"), width)
}

/// The rows a details stack paints at `width`: each line wrapped to the pane's
/// width, the stack cut head-first at the pane's tallest rung — so the identity
/// row and the reason always survive the cut.
pub(super) fn details(lines: &[String], width: usize) -> Vec<String> {
    rows(lines, width, DETAILS_MAX_ROWS, None)
}

/// The rows `lines` take once wrapped to `width`, cut at `max_rows`. `reason`
/// names the line a server's failure reason sits on: when the cut drops part of
/// that line, the last visible row becomes the marker that points at the log.
pub(super) fn rows(
    lines: &[String],
    width: usize,
    max_rows: usize,
    reason: Option<usize>,
) -> Vec<String> {
    let mut rows = Vec::with_capacity(lines.len());
    // How many rows the stack holds once the reason's line is wrapped: a cut
    // that stops short of this dropped some of the reason.
    let mut reason_rows_end = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if rows.len() >= max_rows {
            break;
        }
        rows.extend(wrap_width(line, width));
        if reason == Some(index) {
            reason_rows_end = rows.len();
        }
    }
    if rows.len() > max_rows {
        rows.truncate(max_rows);
        if reason_rows_end > max_rows {
            rows.pop();
            rows.push(marker_row(width));
        }
    }
    rows
}

/// The marker row, clipped to a paint width too narrow to hold it whole: the row
/// never reaches past the width it stands in.
fn marker_row(width: usize) -> String {
    MCP_DETAILS_CUT_MARKER.chars().take(width).collect()
}

/// The `Tools:` rows a server's details paint: the callable names the model sees,
/// sorted and comma-separated, wrapped under the label's indent — and, when they
/// outrun the rows the pane still holds, the count the cut dropped in one `+N
/// more` cue.
pub(super) fn tool_rows(names: &[String], width: usize, max_rows: usize) -> Vec<String> {
    const LABEL: &str = "Tools: ";
    const JOIN: &str = ", ";
    if max_rows == 0 {
        return Vec::new();
    }
    if names.is_empty() {
        return vec![format!("{LABEL}None")];
    }
    let indent = " ".repeat(LABEL.chars().count());
    let content = width.saturating_sub(indent.len()).max(1);
    let mut groups: Vec<(Vec<&str>, usize)> = Vec::new();
    for name in names {
        let cells = display_width(name);
        match groups.last_mut() {
            Some((group, used)) if *used + JOIN.len() + cells <= content => {
                group.push(name.as_str());
                *used += JOIN.len() + cells;
            }
            _ => groups.push((vec![name.as_str()], cells)),
        }
    }

    let line = |idx: usize, group: &[&str]| {
        let prefix = if idx == 0 { LABEL } else { indent.as_str() };
        format!("{prefix}{}", group.join(JOIN))
    };
    let rows = if groups.len() <= max_rows {
        groups
            .iter()
            .enumerate()
            .map(|(idx, (group, _))| line(idx, group))
            .collect::<Vec<_>>()
    } else {
        let shown = max_rows - 1;
        let mut rows = groups
            .iter()
            .take(shown)
            .enumerate()
            .map(|(idx, (group, _))| line(idx, group))
            .collect::<Vec<_>>();
        let dropped: usize = groups[shown..].iter().map(|(group, _)| group.len()).sum();
        let prefix = if rows.is_empty() {
            LABEL
        } else {
            indent.as_str()
        };
        rows.push(format!("{prefix}+{dropped} more"));
        rows
    };
    rows.into_iter().map(|row| ellipsize(&row, width)).collect()
}

// endregion: --- Functions

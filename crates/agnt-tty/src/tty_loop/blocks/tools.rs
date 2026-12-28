//! The `/tools` panel: the Tools table, the highlighted tool's details, and the controls
//! line the panel carries — painted in the composer's place.
//!
//! A tool is one row: its name, the permission action it answers, and whether the
//! persona's surface shows it to the model. The action and the visibility are the
//! kernel's enum and bool; the words are this block's, derived at cell-build time —
//! nothing in the message, the variant, or the row carries a word.
//!
//! The panel is read-only: its rows answer the highlight and the filter, and `Enter` or
//! `Space` is no press, so nothing in it may change. The snapshot the fresh posting
//! carried is all the block paints, and when it holds no row the panel says so.

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_render::catalog::panel::{
    TOOLS_ACTION_ALLOW, TOOLS_ACTION_ASK, TOOLS_ACTION_DENY, TOOLS_CONTROLS_LINE,
    TOOLS_EMPTY_STATE, TOOLS_HEADER, TOOLS_TITLE, TOOLS_VISIBLE_HIDDEN, TOOLS_VISIBLE_SHOWN,
};
use agnt_render::transcript::ir::{ContentLine, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::view::support::ellipsize;
use crate::view::TtyView;

use super::table::{self, RowPlan};

// region:    --- Types

/// The tool name column's floor, as the TUI's table states it.
const NAME_MIN: usize = 18;

/// The `Permission` column's fixed length, as the TUI's table states it.
const PERMISSION: usize = 10;

/// The `Visible` column's fixed length, as the TUI's table states it.
const VISIBLE: usize = 7;

// endregion: --- Types

// region:    --- TtyView

impl TtyView for [&ToolPermissionRow] {
    /// The `/tools` panel: the panel's title with its controls line or the query line, the
    /// column names, one row per tool with the highlighted one marked, and the highlighted
    /// tool's details under them — or the words the panel prints when it holds no row.
    fn panel_rows(
        &self,
        filter: &str,
        selected: Option<usize>,
        width: usize,
        paint: &LoopPaint,
    ) -> Vec<String> {
        let plan = plan(width.saturating_sub(table::MARKER_WIDTH));
        let mut rows = Vec::with_capacity(self.len() + 5);
        rows.push(painted(
            &table::head(TOOLS_TITLE, TOOLS_CONTROLS_LINE, filter, width),
            StyleHint::Muted,
            paint,
        ));
        rows.push(painted(
            &table::marked(&header(&plan), table::PLAIN),
            StyleHint::Muted,
            paint,
        ));
        if self.is_empty() {
            rows.push(painted(
                &ellipsize(TOOLS_EMPTY_STATE, width),
                StyleHint::Muted,
                paint,
            ));
            return rows;
        }
        rows.extend(self.iter().copied().enumerate().map(|(index, row)| {
            let marker = if selected == Some(index) {
                table::HIGHLIGHT
            } else {
                table::PLAIN
            };
            tool_row(row, marker, &plan, paint)
        }));
        if let Some(row) = selected.and_then(|index| self.get(index).copied()) {
            rows.push(String::new());
            rows.extend(
                details(row, width)
                    .into_iter()
                    .map(|line| painted(&line, StyleHint::Normal, paint)),
            );
        }
        rows
    }
}

// endregion: --- TtyView

// region:    --- Support

/// The columns the table paints at `width`: the full three-column table when the
/// paint width holds every floor, the name and the visibility when it loses the
/// permission's column, and the name alone below that.
fn plan(width: usize) -> RowPlan {
    RowPlan::resolve(width, NAME_MIN, PERMISSION, VISIBLE)
        .unwrap_or_else(|| RowPlan::name_only(width))
}

/// The column names over the cells they name.
fn header(plan: &RowPlan) -> String {
    let mut cells = vec![table::cell(TOOLS_HEADER[0], plan.name)];
    if let Some(permission) = plan.middle {
        cells.push(table::cell(TOOLS_HEADER[1], permission));
    }
    if let Some(visible) = plan.last {
        cells.push(table::cell(TOOLS_HEADER[2], visible));
    }
    table::row(&cells)
}

/// One tool's row: its name, the word its permission action reads as, and the word its
/// visibility reads as. The row opens on the marker the highlight gives it.
fn tool_row(row: &ToolPermissionRow, marker: &str, plan: &RowPlan, paint: &LoopPaint) -> String {
    let mut cells = vec![table::cell(&row.name, plan.name)];
    if let Some(permission) = plan.middle {
        cells.push(table::cell(action_word(row.action), permission));
    }
    if let Some(visible) = plan.last {
        cells.push(table::cell(visibility_word(row.visible), visible));
    }
    painted(
        &table::marked(&table::row(&cells), marker),
        StyleHint::Normal,
        paint,
    )
}

/// The details the panel paints for one tool: its name with the two words its row
/// derives, wrapped to the pane's width.
fn details(row: &ToolPermissionRow, width: usize) -> Vec<String> {
    let lines = vec![format!(
        "Tool: {} ({}, {})",
        row.name,
        action_word(row.action),
        visibility_word(row.visible)
    )];
    table::details(&lines, width)
}

/// The word a row's permission cell prints for the kernel action it carries.
fn action_word(action: ToolPermissionAction) -> &'static str {
    match action {
        ToolPermissionAction::Allow => TOOLS_ACTION_ALLOW,
        ToolPermissionAction::Ask => TOOLS_ACTION_ASK,
        ToolPermissionAction::Deny => TOOLS_ACTION_DENY,
    }
}

/// The word a row's visibility cell prints for the flag it carries.
fn visibility_word(visible: bool) -> &'static str {
    if visible {
        TOOLS_VISIBLE_SHOWN
    } else {
        TOOLS_VISIBLE_HIDDEN
    }
}

/// One row painted in `hint`: the seam decides the bytes, and a colours-off paint
/// is the text alone.
fn painted(row: &str, hint: StyleHint, paint: &LoopPaint) -> String {
    ContentLine::single(row.to_string(), hint).styled_line(paint.use_color, &paint.theme)
}

// endregion: --- Support

use agnt_kernel::ToolPermissionAction;
use agnt_render::catalog::panel::{
    TOOLS_ACTION_ALLOW, TOOLS_ACTION_ASK, TOOLS_ACTION_DENY, TOOLS_CONTROLS_LINE, TOOLS_HEADER,
    TOOLS_TITLE, TOOLS_VISIBLE_HIDDEN, TOOLS_VISIBLE_SHOWN,
};
use ratatui::layout::Constraint;
use unicode_width::UnicodeWidthStr;

use crate::{
    runtime::{
        panels::{PICKER_HIGHLIGHT_SYMBOL, picker_query_line, popup_title},
        render::frame::{TABLE_HEADER_ROWS, TABLE_WINDOW_SPARE_ROWS, picker_column_budgets},
        status::format::ellipsize,
    },
    state::ToolsPanelState,
};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct ToolsTableModel {
    pub(in crate::runtime) controls_line: String,
    pub(in crate::runtime) columns: Vec<String>,
    pub(in crate::runtime) rows: Vec<[String; 3]>,
    pub(in crate::runtime) selected: Option<usize>,
    /// The index of the first tool the windowed rows paint.
    pub(in crate::runtime) window_start: usize,
    /// The tools the model walked before it windowed them: the row content the
    /// window is cut from, so the surface's bar tracks the window over all of it.
    pub(in crate::runtime) content_rows: usize,
    pub(in crate::runtime) overflow_cue: Option<String>,
}

/// The tools table's column constraints: the tool name, the permission word,
/// and the visibility word. Shared with the renderer so the ellipsize budget
/// comes from the constraints the table resolves.
pub(in crate::runtime) const TOOLS_TABLE_COLUMNS: [Constraint; 3] = [
    Constraint::Min(18),
    Constraint::Length(10),
    Constraint::Length(7),
];

/// Column spacing of the tools table.
pub(in crate::runtime) const TOOLS_TABLE_COLUMN_SPACING: u16 = 1;

// endregion: --- Types

// region:    --- Functions

/// The tools panel's controls line. The panel is read-only, so the line names
/// the filter and the close key and no action key.
pub(crate) fn tools_panel_controls_line() -> &'static str {
    TOOLS_CONTROLS_LINE
}

/// The Tools panel title: the panel label with its optional overflow cue and no
/// keys hint.
pub(in crate::runtime) fn tools_panel_title(
    overflow_cue: Option<&str>,
    popup_width: u16,
) -> String {
    popup_title(TOOLS_TITLE, overflow_cue, popup_width)
}

/// The rows the tools table paints in a band of `table_height` rows: the table
/// header and the model's spare window row come off. The model windows its rows
/// to this and the arm's column budgets read it as the surface's viewport.
pub(in crate::runtime) fn tools_table_visible_rows(table_height: u16) -> usize {
    usize::from(
        table_height
            .saturating_sub(TABLE_HEADER_ROWS)
            .saturating_sub(TABLE_WINDOW_SPARE_ROWS),
    )
}

impl ToolsPanelState {
    /// The Tools panel's table model: the cells each visible row paints, the
    /// selected row's index among them, and the cue that says what the window
    /// hides.
    pub(in crate::runtime) fn tools_table_model(
        &self,
        table_width: u16,
        table_height: u16,
    ) -> ToolsTableModel {
        // The table carves out the selection column and the column spacing before
        // it resolves the constraints, so the Name cell budget comes from the
        // width the solver gives that column instead of an assumed overhead.
        let budgets = picker_column_budgets(
            table_width,
            UnicodeWidthStr::width(PICKER_HIGHLIGHT_SYMBOL) as u16,
            TOOLS_TABLE_COLUMN_SPACING,
            &TOOLS_TABLE_COLUMNS,
        );
        let name_budget = budgets.first().copied().unwrap_or_default();
        let columns = TOOLS_HEADER.iter().map(|name| name.to_string()).collect();
        let all_rows = self
            .rows_filtered()
            .iter()
            .map(|row| {
                [
                    ellipsize(&row.name, name_budget),
                    action_word(row.action).to_string(),
                    visibility_word(row.visible).to_string(),
                ]
            })
            .collect::<Vec<_>>();

        let selected_global = if all_rows.is_empty() {
            None
        } else {
            Some(self.selection.min(all_rows.len().saturating_sub(1)))
        };

        let visible_body_rows = tools_table_visible_rows(table_height);
        let (window_start, window_len) = if visible_body_rows == 0 || all_rows.is_empty() {
            (0, 0)
        } else {
            let max_start = all_rows.len().saturating_sub(visible_body_rows);
            let start = selected_global
                .unwrap_or(0)
                .saturating_sub(visible_body_rows.saturating_sub(1))
                .min(max_start);
            (start, visible_body_rows)
        };

        let rows = all_rows
            .iter()
            .skip(window_start)
            .take(window_len)
            .cloned()
            .collect::<Vec<_>>();

        let selected = selected_global.and_then(|global| {
            if global >= window_start && global < window_start.saturating_add(rows.len()) {
                Some(global.saturating_sub(window_start))
            } else {
                None
            }
        });

        let overflow_cue = if all_rows.len() > window_len && window_len > 0 {
            let start = window_start.saturating_add(1);
            let end = window_start.saturating_add(window_len).min(all_rows.len());
            Some(format!(
                "{} · {start}-{end} / {}",
                tools_panel_controls_line(),
                all_rows.len()
            ))
        } else {
            None
        };

        // The controls line renders into a one-row rect with no wrap, so it must
        // fit the rendered width itself — an over-wide line hard-clips without a
        // marker at the popup's minimum width.
        let query = self.query();
        let controls_line = if query.is_empty() {
            ellipsize(tools_panel_controls_line(), table_width as usize)
        } else {
            ellipsize(&picker_query_line(query), table_width as usize)
        };

        ToolsTableModel {
            controls_line,
            columns,
            content_rows: all_rows.len(),
            rows,
            selected,
            window_start,
            overflow_cue,
        }
    }
}

// endregion: --- Functions

// region:    --- Support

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

// endregion: --- Support

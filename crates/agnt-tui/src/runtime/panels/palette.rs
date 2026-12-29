use ratatui::layout::Constraint;
use unicode_width::UnicodeWidthStr;

use agnt_render::catalog::picker::PALETTE_HEADER;

use crate::{
    runtime::{
        panels::{PICKER_HIGHLIGHT_SYMBOL, picker_query_hint_line, popup_title},
        render::{
            UnhandledPayload,
            frame::{MODAL_CHROME_ROWS, TABLE_HEADER_ROWS, picker_column_budgets},
        },
        status::format::ellipsize,
    },
    state::{PickerContainer, PickerPayload},
};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct CommandPaletteTableModel {
    pub(in crate::runtime) query_line: String,
    pub(in crate::runtime) columns: Vec<String>,
    pub(in crate::runtime) rows: Vec<[String; 3]>,
    pub(in crate::runtime) selected: Option<usize>,
    /// The index of the first action the windowed rows paint, so a click on a
    /// painted row names its action.
    pub(in crate::runtime) window_start: usize,
    /// The actions the model walked before it windowed them: the row content the
    /// window is cut from, so the surface's bar tracks the window over all of it.
    pub(in crate::runtime) content_rows: usize,
    pub(in crate::runtime) overflow_cue: Option<String>,
}

/// The command palette table's column constraints: the Action label and the
/// Summary text. Shared with the renderer so the ellipsize budgets come from
/// the constraints the table resolves.
pub(in crate::runtime) const COMMAND_PALETTE_COLUMNS: [Constraint; 2] =
    [Constraint::Length(8), Constraint::Min(12)];

/// Column spacing of the command palette table.
pub(in crate::runtime) const COMMAND_PALETTE_COLUMN_SPACING: u16 = 2;

/// The command palette's highlight symbol; its width is the selection column
/// the table carves out before it lays out the data columns.
pub(in crate::runtime) const COMMAND_PALETTE_HIGHLIGHT_SYMBOL: &str = PICKER_HIGHLIGHT_SYMBOL;

// endregion: --- Types

// region:    --- Functions

/// The command palette title: its label and the optional overflow cue.
pub(in crate::runtime) fn command_palette_title(
    overflow_cue: Option<&str>,
    popup_width: u16,
) -> String {
    popup_title("Command Palette", overflow_cue, popup_width)
}

/// The rows the command palette table paints in a popup of `popup_height`: the
/// frame chrome and the hint row come off the popup, then the table header. The
/// model windows its rows to this and the arm's column budgets read it as the
/// surface's viewport.
pub(in crate::runtime) fn command_palette_visible_rows(popup_height: u16) -> usize {
    usize::from(
        popup_height
            .saturating_sub(MODAL_CHROME_ROWS)
            .saturating_sub(TABLE_HEADER_ROWS),
    )
}

impl PickerContainer {
    /// The rows the command palette's table paints for its filtered actions:
    /// the content row count the popup's height is measured from.
    pub(in crate::runtime) fn command_palette_row_count(&self) -> usize {
        self.active_state()
            .map_or(0, |state| state.filtered().len())
    }

    /// The Command Palette's table model: the cells each visible row paints, the
    /// selected row's index among them, and the cue that says what the window
    /// hides.
    pub(in crate::runtime) fn command_palette_table_model(
        &self,
        table_width: u16,
        popup_height: u16,
    ) -> CommandPaletteTableModel {
        let Some(picker_state) = self.active_state() else {
            return CommandPaletteTableModel {
                query_line: String::new(),
                columns: Vec::new(),
                rows: Vec::new(),
                selected: None,
                window_start: 0,
                content_rows: 0,
                overflow_cue: None,
            };
        };
        let actions = picker_state.filtered();
        // The table carves out the selection column and the column spacing before
        // it resolves the constraints, so derive each cell budget from the width
        // the solver gives that column instead of assuming the constraints fit:
        // below a 24-column table the Summary minimum pins that column and the
        // Action column takes the remainder.
        let budgets = picker_column_budgets(
            table_width,
            UnicodeWidthStr::width(COMMAND_PALETTE_HIGHLIGHT_SYMBOL) as u16,
            COMMAND_PALETTE_COLUMN_SPACING,
            &COMMAND_PALETTE_COLUMNS,
        );
        let action_budget = budgets.first().copied().unwrap_or_default();
        let summary_budget = budgets.get(1).copied().unwrap_or_default();
        let columns = PALETTE_HEADER.map(str::to_string).to_vec();

        let unhandled = UnhandledPayload::new("command palette");
        let all_rows = actions
            .iter()
            .map(|opt| {
                let PickerPayload::Command(action) = &opt.payload else {
                    unhandled.warn(&opt.payload);
                    return [
                        ellipsize(&opt.display, action_budget),
                        String::new(),
                        String::new(),
                    ];
                };
                [
                    ellipsize(action.label(), action_budget),
                    ellipsize(action.summary(), summary_budget),
                    String::new(),
                ]
            })
            .collect::<Vec<_>>();

        let selected_global = if all_rows.is_empty() {
            None
        } else {
            Some(picker_state.selection.min(all_rows.len().saturating_sub(1)))
        };

        let visible_body_rows = command_palette_visible_rows(popup_height);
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
            Some(format!("{}-{} / {}", start, end, all_rows.len()))
        } else {
            None
        };

        CommandPaletteTableModel {
            query_line: picker_query_hint_line(&picker_state.query, table_width),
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

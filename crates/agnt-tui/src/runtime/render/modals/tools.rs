use agnt_render::catalog::panel::TOOLS_EMPTY_STATE;
use ratatui::{
    Frame,
    layout::{Margin, Rect},
    text::Line,
    widgets::{Cell, Row},
};

use crate::runtime::panels::{TOOLS_TABLE_COLUMN_SPACING, TOOLS_TABLE_COLUMNS, tools_panel_title};
use crate::runtime::render::frame::popup_body_rows;
use crate::runtime::render::picker_table::{PickerTableLayout, render_picker_table};
use crate::runtime::render::{render_empty_state, render_modal_frame, render_popup_hint_row};

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(super) fn render_tools_panel(&self, frame: &mut Frame, popup: Rect) {
        let inner = popup.inner(Margin {
            vertical: 1,
            horizontal: 1,
        });
        let rows = popup_body_rows(inner, 0);

        let model = self
            .state
            .status
            .tools
            .tools_table_model(rows[1].width, rows[1].height);
        let title = tools_panel_title(model.overflow_cue.as_deref(), popup.width);
        render_modal_frame(frame, popup, title, &self.theme);

        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(model.controls_line.clone()),
            &self.theme,
        );

        if model.rows.is_empty() {
            render_empty_state(frame, rows[1], TOOLS_EMPTY_STATE, &self.theme);
        } else {
            let table_rows = model.rows.iter().map(|row| {
                Row::new(vec![
                    Cell::from(row[0].clone()),
                    Cell::from(row[1].clone()),
                    Cell::from(row[2].clone()),
                ])
            });
            render_picker_table(
                frame,
                rows[1],
                Row::new(model.columns.clone()),
                table_rows,
                PickerTableLayout {
                    columns: &TOOLS_TABLE_COLUMNS,
                    spacing: TOOLS_TABLE_COLUMN_SPACING,
                },
                model.selected,
                &self.theme,
            );
        }
    }
}

// endregion: --- RuntimeCoordinator

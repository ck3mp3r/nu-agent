use agnt_render::catalog::panel::TOOLS_EMPTY_STATE;
use ratatui::{
    Frame,
    layout::Rect,
    text::Line,
    widgets::{Cell, Row},
};

use crate::runtime::panels::{
    TOOLS_TABLE_COLUMN_SPACING, TOOLS_TABLE_COLUMNS, tools_panel_title, tools_table_visible_rows,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, TABLE_WINDOW_SPARE_ROWS,
    modal_rect_for_panel, popup_body_rows, popup_content_rect, rows_u16,
};
use crate::runtime::render::picker_table::PickerTableLayout;
use crate::runtime::render::{
    ScrollSurface, ScrollSurfaceState, TableScroll, render_empty_state, render_modal_frame,
    render_popup_hint_row, table_column_width,
};

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(super) fn render_tools_panel(&self, frame: &mut Frame, area: Rect) {
        let content_height = MODAL_CHROME_ROWS
            .saturating_add(TABLE_HEADER_ROWS)
            .saturating_add(TABLE_WINDOW_SPARE_ROWS)
            .saturating_add(rows_u16(self.state.status.tools.rows_filtered().len()));
        let popup = modal_rect_for_panel(area, ModalPanelKind::Tools, Some(content_height));
        let inner = popup_content_rect(popup);
        let rows = popup_body_rows(inner, 0);

        let table_width = table_column_width(
            rows[1].width,
            self.state.status.tools.rows_filtered().len(),
            tools_table_visible_rows(rows[1].height),
        );
        let model = self
            .state
            .status
            .tools
            .tools_table_model(table_width, rows[1].height);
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
            let table_rows = model
                .rows
                .iter()
                .map(|row| {
                    Row::new(vec![
                        Cell::from(row[0].clone()),
                        Cell::from(row[1].clone()),
                        Cell::from(row[2].clone()),
                    ])
                })
                .collect::<Vec<_>>();
            let mut scroll = ScrollSurfaceState::default();
            frame.render_stateful_widget(
                ScrollSurface::table(
                    Row::new(model.columns.clone()),
                    table_rows,
                    PickerTableLayout {
                        columns: &TOOLS_TABLE_COLUMNS,
                        spacing: TOOLS_TABLE_COLUMN_SPACING,
                    },
                    model.selected,
                    TableScroll::Windowed {
                        base: model.window_start,
                        content: model.content_rows,
                    },
                    &self.theme,
                ),
                rows[1],
                &mut scroll,
            );
        }
    }
}

// endregion: --- RuntimeCoordinator

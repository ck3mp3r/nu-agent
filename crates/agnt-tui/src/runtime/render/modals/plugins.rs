use ratatui::{
    Frame,
    layout::{Margin, Rect},
    text::{Line, Text},
    widgets::{Cell, Paragraph, Row},
};

use crate::runtime::panels::{
    PLUGINS_TABLE_COLUMN_SPACING, PLUGINS_TABLE_COLUMNS, details_height_for_inner_height,
    plugins_panel_title,
};
use crate::runtime::render::frame::popup_body_rows;
use crate::runtime::render::picker_table::{PickerTableLayout, render_picker_table};
use crate::runtime::render::{render_modal_frame, render_popup_hint_row};

use crate::runtime::RuntimeCoordinator;
use crate::state::PluginRowState;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(super) fn render_plugins_panel(&self, frame: &mut Frame, popup: Rect) {
        let inner = popup.inner(Margin {
            vertical: 1,
            horizontal: 1,
        });
        // The rows the pane paints, sized to the rect it paints them in:
        // the ladder is the cap, and the stack is wrapped to the pane's
        // width so what the table gives up is exactly what is drawn.
        let details_height = details_height_for_inner_height(inner.height);
        let details = self
            .state
            .status
            .plugin
            .painted_details_rows(details_height, inner.width);
        let details_rows = details.len() as u16;
        // One blank row above the details keeps the table's last row off
        // the details' first line. An empty pane claims no rows at all.
        let details_gap = u16::from(details_rows > 0);
        let details_rows_with_gap = details_rows + details_gap;

        let rows = popup_body_rows(inner, details_rows_with_gap);

        let model = self
            .state
            .status
            .plugin
            .plugins_table_model(rows[1].width, rows[1].height);
        let title = plugins_panel_title(model.overflow_cue.as_deref(), popup.width);
        render_modal_frame(frame, popup, title, &self.theme);

        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(model.controls_line.clone()),
            &self.theme,
        );

        // A skipped plugin's row carries the error style, so the row it
        // names reads apart from a running plugin at a glance. A plugin still
        // loading keeps the plain row: it has no outcome to report yet.
        let table_rows = model.rows.iter().map(|row| {
            let table_row = Row::new(
                row.cells
                    .iter()
                    .map(|cell| Cell::from(cell.clone()))
                    .collect::<Vec<_>>(),
            );
            if row.state == PluginRowState::Skipped {
                table_row.style(self.theme.status_failed)
            } else {
                table_row
            }
        });
        render_picker_table(
            frame,
            rows[1],
            Row::new(model.columns.clone()),
            table_rows,
            PickerTableLayout {
                columns: &PLUGINS_TABLE_COLUMNS,
                spacing: PLUGINS_TABLE_COLUMN_SPACING,
            },
            model.selected,
            &self.theme,
        );

        if !details.is_empty() {
            // The pane renders into the bottom `details_rows` of its rect,
            // so the gap row above it stays base background.
            let details_rect = Rect {
                y: rows[2].y.saturating_add(details_gap),
                height: details_rows,
                ..rows[2]
            };
            frame.render_widget(Paragraph::new(Text::from(details)), details_rect);
        }
    }
}

// endregion: --- RuntimeCoordinator

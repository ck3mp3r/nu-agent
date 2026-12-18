use ratatui::{
    Frame,
    layout::{Margin, Rect},
    text::{Line, Text},
    widgets::{Cell, Paragraph, Row},
};

use crate::runtime::panels::{
    MCP_TABLE_COLUMN_SPACING, MCP_TABLE_COLUMNS, details_height_for_inner_height, mcp_panel_title,
};
use crate::runtime::render::frame::popup_body_rows;
use crate::runtime::render::picker_table::{PickerTableLayout, render_picker_table};
use crate::runtime::render::{render_modal_frame, render_popup_hint_row};

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(super) fn render_mcp_panel(&self, frame: &mut Frame, popup: Rect) {
        let inner = popup.inner(Margin {
            vertical: 1,
            horizontal: 1,
        });
        let details_height = details_height_for_inner_height(inner.height);
        // The rows the pane paints, sized to the rect it paints them in:
        // the ladder is the cap and the marker stands in for a cut
        // reason. The pane's last row is the popup's bottom inner row
        // and the table takes every row above it.
        let details = self
            .state
            .status
            .mcp
            .painted_details_rows(details_height, inner.width);
        let details_rows = details.len() as u16;
        // One blank row above the details keeps the table's last row off
        // the details' first line, the same gap the picker footer
        // carries. An empty pane claims no rows at all.
        let details_gap = u16::from(details_rows > 0);
        let details_rows_with_gap = details_rows + details_gap;

        let rows = popup_body_rows(inner, details_rows_with_gap);

        let model = self
            .state
            .status
            .mcp
            .mcp_table_model(rows[1].width, rows[1].height);
        let title = mcp_panel_title(model.overflow_cue.as_deref(), popup.width);
        render_modal_frame(frame, popup, title, &self.theme);

        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(model.controls_line.clone()),
            &self.theme,
        );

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
                columns: &MCP_TABLE_COLUMNS,
                spacing: MCP_TABLE_COLUMN_SPACING,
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

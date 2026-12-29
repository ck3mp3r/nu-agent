use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Text},
    widgets::{Cell, Paragraph, Row},
};

use crate::runtime::panels::{
    PANEL_DETAILS_MAX_ROWS, PLUGINS_TABLE_COLUMN_SPACING, PLUGINS_TABLE_COLUMNS,
    details_height_for_inner_height, details_inner_height_for_rows, plugins_panel_title,
    plugins_table_visible_rows,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, TABLE_WINDOW_SPARE_ROWS,
    modal_rect_for_panel, modal_width_for_panel, popup_body_rows, popup_content_rect,
    popup_content_width, rows_u16,
};
use crate::runtime::render::picker_table::PickerTableLayout;
use crate::runtime::render::{
    ScrollSurface, ScrollSurfaceState, TableScroll, render_modal_frame, render_popup_hint_row,
    table_column_width,
};

use crate::runtime::RuntimeCoordinator;
use crate::state::PluginRowState;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(super) fn render_plugins_panel(&self, frame: &mut Frame, area: Rect) {
        // Measure the popup from the rows it paints: every plugin, the frame
        // chrome, the table header and its spare window row, and the details
        // pane at the ladder's ceiling — the inner height is not resolved yet.
        let inner_width = popup_content_width(modal_width_for_panel(area, ModalPanelKind::Plugins));
        let measured_details = self
            .state
            .status
            .plugin
            .painted_details_rows(PANEL_DETAILS_MAX_ROWS, inner_width);
        let measured_details_rows = rows_u16(measured_details.len());
        let content_height = MODAL_CHROME_ROWS
            .saturating_add(TABLE_HEADER_ROWS)
            .saturating_add(TABLE_WINDOW_SPARE_ROWS)
            .saturating_add(rows_u16(self.state.status.plugin.plugins_filtered().len()))
            .saturating_add(measured_details_rows)
            .saturating_add(u16::from(measured_details_rows > 0))
            // The details ladder hands the pane its rows only from an inner
            // height that reaches them, so the request clears that too.
            .max(details_inner_height_for_rows(measured_details_rows).saturating_add(2));
        let popup = modal_rect_for_panel(area, ModalPanelKind::Plugins, Some(content_height));
        let inner = popup_content_rect(popup);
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

        let table_width = table_column_width(
            rows[1].width,
            self.state.status.plugin.plugins_filtered().len(),
            plugins_table_visible_rows(rows[1].height),
        );
        let model = self
            .state
            .status
            .plugin
            .plugins_table_model(table_width, rows[1].height);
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
        let table_rows = model
            .rows
            .iter()
            .map(|row| {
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
            })
            .collect::<Vec<_>>();
        let mut scroll = ScrollSurfaceState::default();
        frame.render_stateful_widget(
            ScrollSurface::table(
                Row::new(model.columns.clone()),
                table_rows,
                PickerTableLayout {
                    columns: &PLUGINS_TABLE_COLUMNS,
                    spacing: PLUGINS_TABLE_COLUMN_SPACING,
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

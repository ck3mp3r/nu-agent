use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Cell, Row},
};

use crate::runtime::panels::{
    COMMAND_PALETTE_COLUMN_SPACING, COMMAND_PALETTE_COLUMNS, command_palette_title,
    command_palette_visible_rows,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, modal_rect_for_panel, popup_body_rows,
    popup_content_rect, rows_u16,
};
use crate::runtime::render::picker_table::{PickerTableLayout, picker_table_hit};
use crate::runtime::render::{
    ScrollSurface, ScrollSurfaceState, TableScroll, render_modal_frame, render_popup_hint_row,
    table_column_width,
};
use crate::state::PickerTableHit;

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_command_palette(
        &self,
        frame: &mut Frame,
        area: Rect,
    ) -> Option<PickerTableHit> {
        // Size the popup to its actions: every filtered action claims one table
        // row, and the frame claims its chrome, the hint band, and the header.
        let content_height = rows_u16(self.state.picker.command_palette_row_count())
            .saturating_add(MODAL_CHROME_ROWS)
            .saturating_add(TABLE_HEADER_ROWS);
        let popup =
            modal_rect_for_panel(area, ModalPanelKind::CommandPalette, Some(content_height));
        // The band the table paints into: the frame insets the popup by one cell
        // per side and the hint row claims the content's first row, so the arm
        // resolves the band before the frame draws and the model's cell budgets
        // come from the widths the table solver has once the surface claims its
        // bar column.
        let band = popup_body_rows(popup_content_rect(popup), 0)[1];
        let popup_height = popup.height;
        let table_width = table_column_width(
            band.width,
            self.state.picker.command_palette_row_count(),
            command_palette_visible_rows(popup_height),
        );

        let model = self
            .state
            .picker
            .command_palette_table_model(table_width, popup_height);

        let inner = render_modal_frame(
            frame,
            popup,
            command_palette_title(model.overflow_cue.as_deref(), popup.width),
            &self.theme,
        );
        let rows = popup_body_rows(inner, 0);

        render_popup_hint_row(frame, rows[0], model.query_line.clone().into(), &self.theme);

        let table_rows = model
            .rows
            .iter()
            .map(|row| Row::new(vec![Cell::from(row[0].clone()), Cell::from(row[1].clone())]))
            .collect::<Vec<_>>();

        let mut scroll = ScrollSurfaceState::default();
        frame.render_stateful_widget(
            ScrollSurface::table(
                Row::new(model.columns.clone()),
                table_rows,
                PickerTableLayout {
                    columns: &COMMAND_PALETTE_COLUMNS,
                    spacing: COMMAND_PALETTE_COLUMN_SPACING,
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
        // The model windows its own rows and the surface paints that window from
        // its first row: the click map starts at the window's first option.
        let row_options: Vec<Option<usize>> = (model.window_start
            ..model.window_start.saturating_add(model.rows.len()))
            .map(Some)
            .collect();
        Some(picker_table_hit(rows[1], 0, &row_options))
    }
}

// endregion: --- RuntimeCoordinator

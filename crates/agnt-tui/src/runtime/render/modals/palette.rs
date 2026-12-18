use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Cell, Row},
};

use crate::runtime::panels::{
    COMMAND_PALETTE_COLUMN_SPACING, COMMAND_PALETTE_COLUMNS, command_palette_title,
};
use crate::runtime::render::frame::{ModalPanelKind, modal_rect_for_panel, popup_body_rows};
use crate::runtime::render::picker_table::{PickerTableLayout, render_picker_table};
use crate::runtime::render::{render_modal_frame, render_popup_hint_row};

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_command_palette(&self, frame: &mut Frame, area: Rect) {
        let popup = modal_rect_for_panel(area, ModalPanelKind::CommandPalette);
        // The modal frame insets the popup by one cell per side, so the table
        // width is known before the frame renders and the model's cell budgets
        // come from the widths the table solver resolves for it.
        let table_width = popup.width.saturating_sub(2);
        let popup_height = popup.height;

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
            .map(|row| Row::new(vec![Cell::from(row[0].clone()), Cell::from(row[1].clone())]));

        render_picker_table(
            frame,
            rows[1],
            Row::new(model.columns.clone()),
            table_rows,
            PickerTableLayout {
                columns: &COMMAND_PALETTE_COLUMNS,
                spacing: COMMAND_PALETTE_COLUMN_SPACING,
            },
            model.selected,
            &self.theme,
        );
    }
}

// endregion: --- RuntimeCoordinator

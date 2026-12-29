use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    text::Line,
    widgets::{Cell, Row},
};

use agnt_render::catalog::picker::LEVEL_HEADER;

use crate::runtime::panels::{
    REASONING_PICKER_EMPTY_STATE_MESSAGE, picker_query_hint_line, popup_title,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, modal_rect_for_panel, popup_body_rows,
    rows_u16,
};
use crate::runtime::render::picker_table::{PickerTableLayout, picker_table_hit};
use crate::runtime::render::{
    ScrollSurface, ScrollSurfaceState, TableScroll, render_empty_state, render_modal_frame,
    render_popup_hint_row, table_band_body_rows, table_column_width,
};
use crate::runtime::status::format::ellipsize;
use crate::state::PickerTableHit;

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_model_level_picker(
        &self,
        frame: &mut Frame,
        area: Rect,
    ) -> Option<PickerTableHit> {
        let picker_state = self.state.picker.active_state();
        let options = picker_state
            .map(|state| state.filtered())
            .unwrap_or_default();
        let content_height = rows_u16(options.len())
            .saturating_add(MODAL_CHROME_ROWS)
            .saturating_add(TABLE_HEADER_ROWS);
        let popup = modal_rect_for_panel(area, ModalPanelKind::ModelLevels, Some(content_height));
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Reasoning", None, popup.width),
            &self.theme,
        );
        let picker_state = picker_state?;
        let rows = popup_body_rows(inner, 0);
        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(picker_query_hint_line(&picker_state.query, rows[0].width)),
            &self.theme,
        );

        if options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                REASONING_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
            return None;
        }

        // The Level column absorbs the width left over by the selection column
        // and the column spacing, as the theme picker does, less the bar column
        // when the list overflows its band.
        let table_width =
            table_column_width(rows[1].width, options.len(), table_band_body_rows(rows[1]));
        let level_budget = table_width.saturating_sub(3) as usize;
        let table_rows = options
            .iter()
            .map(|opt| Row::new(vec![Cell::from(ellipsize(&opt.display, level_budget))]))
            .collect::<Vec<_>>();
        let mut scroll = ScrollSurfaceState::default();
        frame.render_stateful_widget(
            ScrollSurface::table(
                Row::new(LEVEL_HEADER),
                table_rows,
                PickerTableLayout {
                    columns: &[Constraint::Min(12)],
                    spacing: 1,
                },
                Some(picker_state.selection),
                TableScroll::Resolved,
                &self.theme,
            ),
            rows[1],
            &mut scroll,
        );
        // The surface writes the first row it painted back into the state, so
        // the click map names the rows the table actually shows.
        let row_options: Vec<Option<usize>> = (0..options.len()).map(Some).collect();
        Some(picker_table_hit(rows[1], scroll.offset(), &row_options))
    }
}

// endregion: --- RuntimeCoordinator

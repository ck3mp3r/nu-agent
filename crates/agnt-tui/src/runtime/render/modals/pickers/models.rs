use ratatui::{
    Frame,
    layout::Rect,
    text::Line,
    widgets::{Cell, Row},
};
use unicode_width::UnicodeWidthStr;

use agnt_render::catalog::picker::MODEL_HEADER;

use crate::runtime::panels::{
    MODEL_PICKER_EMPTY_STATE_MESSAGE, PICKER_FOOTER_MAX_ROWS, PICKER_HIGHLIGHT_SYMBOL,
    picker_details_height_for_inner_height, picker_query_hint_line, popup_title,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, modal_rect_for_panel,
    modal_width_for_panel, picker_column_budgets, popup_body_rows, popup_content_width, rows_u16,
};
use crate::runtime::render::picker_table::{
    PickerTableLayout, SectionedRows, blank_picker_row, picker_table_hit,
};
use crate::runtime::render::{
    PickerFooter, ScrollSurface, ScrollSurfaceState, TableScroll, UnhandledPayload,
    render_empty_state, render_modal_frame, render_popup_hint_row, table_band_body_rows,
    table_column_width,
};
use crate::runtime::status::format::ellipsize;
use crate::state::{PickerPayload, PickerTableHit};
use crate::view::TuiView;

use super::{
    LIST_TEXT_INDENT, MODEL_PICKER_COLUMN_SPACING, MODEL_PICKER_COLUMNS, MODEL_PICKER_TEXT_INDENT,
    footer_ladder_height,
};
use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_model_picker(
        &self,
        frame: &mut Frame,
        area: Rect,
    ) -> Option<PickerTableHit> {
        // Measure the popup from the rows it paints: every option plus its
        // provider head, the frame chrome, the table header, and the footer at
        // the ladder's ceiling — the inner height is not resolved yet, so the
        // footer is measured at its cap.
        let picker_state = self.state.picker.active_state();
        let options = picker_state
            .map(|state| state.filtered())
            .unwrap_or_default();
        let selection = picker_state.map_or(0, |state| state.selection);
        let footer_width = popup_content_width(modal_width_for_panel(area, ModalPanelKind::Models));
        let footer_text = options
            .get(selection)
            .and_then(|selected| match &selected.payload {
                PickerPayload::Model { identity, .. } => Some(identity.as_str()),
                _ => None,
            });
        let measured = PickerFooter::measure(
            footer_text,
            MODEL_PICKER_TEXT_INDENT,
            footer_width,
            PICKER_FOOTER_MAX_ROWS,
        );
        let table_rows = options.len() + options.section_head_count();
        let content_height = rows_u16(table_rows)
            .saturating_add(MODAL_CHROME_ROWS)
            .saturating_add(TABLE_HEADER_ROWS)
            .saturating_add(measured.height())
            // The footer ladder hands the footer its rows only from an inner
            // height that reaches them, so the request clears that too.
            .max(footer_ladder_height(measured.height()));
        let popup = modal_rect_for_panel(area, ModalPanelKind::Models, Some(content_height));
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Models", None, popup.width),
            &self.theme,
        );
        let picker_state = picker_state?;
        // The footer component wraps the selected text, caps it at the ladder
        // value, and bottom-pins its rect against the inner area's last row.
        let reserved_height = picker_details_height_for_inner_height(inner.height);
        let footer = PickerFooter::measure(
            footer_text,
            MODEL_PICKER_TEXT_INDENT,
            footer_width,
            reserved_height,
        );
        let rows = popup_body_rows(inner, footer.height());
        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(picker_query_hint_line(&picker_state.query, rows[0].width)),
            &self.theme,
        );

        let mut hit = None;
        if options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                MODEL_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            let unhandled = UnhandledPayload::new("model picker");
            // Build rows with provider headers
            // The MODEL column takes the table remainder, so its width comes from
            // the constraints the table solver resolves, the same way the agents
            // picker derives its cell budgets.
            let budgets = picker_column_budgets(
                table_column_width(rows[1].width, table_rows, table_band_body_rows(rows[1])),
                UnicodeWidthStr::width(PICKER_HIGHLIGHT_SYMBOL) as u16,
                MODEL_PICKER_COLUMN_SPACING,
                &MODEL_PICKER_COLUMNS,
            );
            // The identity cell carries a 2-space indent inside its column, so its
            // text budget is the MODEL column width minus that indent.
            let identity_budget = budgets
                .first()
                .copied()
                .unwrap_or_default()
                .saturating_sub(usize::from(MODEL_PICKER_TEXT_INDENT - LIST_TEXT_INDENT));
            let sectioned = SectionedRows::sectioned(
                &options,
                picker_state.selection,
                &self.theme,
                |opt| {
                    let PickerPayload::Model {
                        identity,
                        configured,
                        context_window,
                        cost,
                        ..
                    } = &opt.payload
                    else {
                        unhandled.warn(&opt.payload);
                        return blank_picker_row(MODEL_PICKER_COLUMNS.len());
                    };
                    let configured = *configured;
                    let context_window = *context_window;
                    let active = if opt.id == self.state.status.identity.active_model.model {
                        "*"
                    } else {
                        ""
                    };
                    // A row is unavailable when the session's consumed tokens do
                    // not fit its context window. The active model is not a
                    // switch target, so it never dims.
                    let unavailable = active.is_empty()
                        && self
                            .state
                            .status
                            .tokens
                            .latest_total_tokens
                            .zip(context_window.map(u64::from))
                            .is_some_and(|(consumed, window)| consumed >= window);
                    let configured_glyph = if configured { "◆" } else { "" };
                    let context_cell = context_window
                        .map(|n| format!("{}k", n / 1000))
                        .unwrap_or_default();
                    let cost_cell = cost.map(|price| price.price_cell()).unwrap_or_default();
                    let mut row = Row::new(vec![
                        Cell::from(format!("  {}", ellipsize(identity, identity_budget))),
                        Cell::from(Line::from(context_cell).right_aligned()),
                        Cell::from(Line::from(cost_cell).right_aligned()),
                        Cell::from(active),
                        Cell::from(configured_glyph),
                    ]);
                    if unavailable {
                        row = row.style(self.theme.picker_row_unavailable);
                    }
                    row
                },
                |opt| match &opt.payload {
                    PickerPayload::Model {
                        provider_display_name,
                        ..
                    } => provider_display_name.clone(),
                    other => {
                        unhandled.warn(other);
                        opt.section.clone().unwrap_or_default()
                    }
                },
            );

            let header = Row::new(vec![
                Cell::from(MODEL_HEADER[0]),
                Cell::from(Line::from(MODEL_HEADER[1]).right_aligned()),
                Cell::from(Line::from(MODEL_HEADER[2]).right_aligned()),
                Cell::from(""),
                Cell::from(""),
            ]);
            let mut scroll = ScrollSurfaceState::default();
            frame.render_stateful_widget(
                ScrollSurface::table(
                    header,
                    sectioned.rows,
                    PickerTableLayout {
                        columns: &MODEL_PICKER_COLUMNS,
                        spacing: MODEL_PICKER_COLUMN_SPACING,
                    },
                    sectioned.selected,
                    TableScroll::Resolved,
                    &self.theme,
                ),
                rows[1],
                &mut scroll,
            );
            // The surface writes the first row it painted back into the state,
            // so the click map names the rows the table actually shows.
            hit = Some(picker_table_hit(
                rows[1],
                scroll.offset(),
                &sectioned.row_options,
            ));
        }

        // The ladder omits the bottom band when the footer claims no rows.
        if let Some(footer_rect) = rows.get(2) {
            footer.render(frame, *footer_rect, &self.theme);
        }
        hit
    }
}

// endregion: --- RuntimeCoordinator

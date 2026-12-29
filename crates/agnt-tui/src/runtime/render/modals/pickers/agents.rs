use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    text::Line,
    widgets::{Cell, Row},
};

use agnt_render::catalog::picker::AGENT_HEADER;

use crate::runtime::panels::{
    AGENT_PICKER_EMPTY_STATE_MESSAGE, PICKER_FOOTER_MAX_ROWS,
    picker_details_height_for_inner_height, picker_query_hint_line, popup_title,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, modal_rect_for_panel,
    modal_width_for_panel, picker_column_budgets, popup_body_rows, popup_content_width, rows_u16,
};
use crate::runtime::render::picker_table::{PickerTableLayout, blank_picker_row, picker_table_hit};
use crate::runtime::render::{
    PickerFooter, ScrollSurface, ScrollSurfaceState, TableScroll, UnhandledPayload,
    render_empty_state, render_modal_frame, render_popup_hint_row, table_band_body_rows,
    table_column_width,
};
use crate::runtime::status::format::ellipsize;
use crate::state::{PickerPayload, PickerTableHit};

use super::{LIST_TEXT_INDENT, footer_ladder_height};
use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_agent_picker(
        &self,
        frame: &mut Frame,
        area: Rect,
    ) -> Option<PickerTableHit> {
        let picker_state = self.state.picker.active_state();
        let options = picker_state
            .map(|state| state.filtered())
            .unwrap_or_default();
        let selection = picker_state.map_or(0, |state| state.selection);
        let footer_width = popup_content_width(modal_width_for_panel(area, ModalPanelKind::Agents));
        let footer_text = options
            .get(selection)
            .and_then(|selected| match &selected.payload {
                PickerPayload::Agent { name, description } => Some(match description {
                    Some(description) => format!("{name} — {description}"),
                    None => name.clone(),
                }),
                _ => None,
            });
        let measured = PickerFooter::measure(
            footer_text.as_deref(),
            LIST_TEXT_INDENT,
            footer_width,
            PICKER_FOOTER_MAX_ROWS,
        );
        let content_height = rows_u16(options.len())
            .saturating_add(MODAL_CHROME_ROWS)
            .saturating_add(TABLE_HEADER_ROWS)
            .saturating_add(measured.height())
            // The footer ladder hands the footer its rows only from an inner
            // height that reaches them, so the request clears that too.
            .max(footer_ladder_height(measured.height()));
        let popup = modal_rect_for_panel(area, ModalPanelKind::Agents, Some(content_height));
        let inner = render_modal_frame(
            frame,
            popup,
            popup_title("Agent", None, popup.width),
            &self.theme,
        );
        let picker_state = picker_state?;
        let reserved_height = picker_details_height_for_inner_height(inner.height);
        let footer = PickerFooter::measure(
            footer_text.as_deref(),
            LIST_TEXT_INDENT,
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
                AGENT_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            // The table resolves a selection column, the column spacing, and
            // then the constraints, so derive each cell budget from the width
            // the solver gives that column instead of assuming the two Min
            // columns equalize: below a 46-column table the Description
            // minimum pins that column and the name column takes the remainder.
            let columns = [
                Constraint::Min(12),
                Constraint::Min(20),
                Constraint::Length(1),
            ];
            let selection_width = 2;
            let column_spacing = 1;
            // The table's columns resolve against the band less the bar column
            // the overflowing options claim.
            let table_width =
                table_column_width(rows[1].width, options.len(), table_band_body_rows(rows[1]));
            let budgets =
                picker_column_budgets(table_width, selection_width, column_spacing, &columns);
            let name_budget = budgets.first().copied().unwrap_or_default();
            let description_budget = budgets.get(1).copied().unwrap_or_default();
            let unhandled = UnhandledPayload::new("agent picker");
            let table_rows: Vec<Row> = options
                .iter()
                .map(|opt| {
                    let PickerPayload::Agent { name, description } = &opt.payload else {
                        unhandled.warn(&opt.payload);
                        return blank_picker_row(columns.len());
                    };
                    let active = if Some(opt.id.as_str())
                        == self.state.status.identity.active_agent_identity.as_deref()
                    {
                        "*"
                    } else {
                        ""
                    };
                    Row::new(vec![
                        Cell::from(ellipsize(name, name_budget)),
                        Cell::from(ellipsize(
                            description.as_deref().unwrap_or_default(),
                            description_budget,
                        )),
                        Cell::from(active),
                    ])
                })
                .collect();
            let mut scroll = ScrollSurfaceState::default();
            frame.render_stateful_widget(
                ScrollSurface::table(
                    Row::new(AGENT_HEADER),
                    table_rows,
                    PickerTableLayout {
                        columns: &columns,
                        spacing: column_spacing,
                    },
                    Some(picker_state.selection),
                    TableScroll::Resolved,
                    &self.theme,
                ),
                rows[1],
                &mut scroll,
            );
            // The surface writes the first row it painted back into the state,
            // so the click map names the rows the table actually shows.
            let row_options: Vec<Option<usize>> = (0..options.len()).map(Some).collect();
            hit = Some(picker_table_hit(rows[1], scroll.offset(), &row_options));
        }

        // The ladder omits the bottom band when the footer claims no rows.
        if let Some(footer_rect) = rows.get(2) {
            footer.render(frame, *footer_rect, &self.theme);
        }
        hit
    }
}

// endregion: --- RuntimeCoordinator

use agnt_render::catalog::SessionDay;
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    widgets::{Cell, Row},
};

use crate::runtime::panels::{
    PICKER_FOOTER_MAX_ROWS, picker_details_height_for_inner_height, popup_title,
};
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, TABLE_HEADER_ROWS, modal_rect_for_panel,
    modal_width_for_panel, popup_body_rows, popup_content_rect, popup_content_width, rows_u16,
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

use super::pickers::{LIST_TEXT_INDENT, footer_ladder_height};
use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_session_picker(
        &self,
        frame: &mut Frame,
        area: Rect,
    ) -> Option<PickerTableHit> {
        // Measure the popup from the rows it paints: every session plus its day
        // head, the frame chrome, the table header, and the footer at the
        // ladder's ceiling — the inner height is not resolved yet.
        let picker_state = self.state.picker.active_state();
        let options = picker_state
            .map(|state| state.filtered())
            .unwrap_or_default();
        let selection = picker_state.map_or(0, |state| state.selection);
        let footer_width =
            popup_content_width(modal_width_for_panel(area, ModalPanelKind::Sessions));
        let footer_text = options
            .get(selection)
            .and_then(|selected| match &selected.payload {
                // A session with no recorded title has no cue to show: the fallback
                // label is gone, so an unknown title stays blank.
                PickerPayload::Session { title, .. } => title.clone(),
                _ => None,
            });
        let measured = PickerFooter::measure(
            footer_text.as_deref(),
            LIST_TEXT_INDENT,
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
        let popup = modal_rect_for_panel(area, ModalPanelKind::Sessions, Some(content_height));
        let reserved_height =
            picker_details_height_for_inner_height(popup.height.saturating_sub(2));
        let footer = PickerFooter::measure(
            footer_text.as_deref(),
            LIST_TEXT_INDENT,
            footer_width,
            reserved_height,
        );
        // The band the table paints into, resolved before the frame draws so the
        // model's cell budgets shrink by the bar column the rows claim.
        let band = popup_body_rows(popup_content_rect(popup), footer.height())[1];
        let table_width = table_column_width(popup.width, table_rows, table_band_body_rows(band));
        let model = self.state.picker.session_picker_table_model(
            popup.height.saturating_sub(footer.height()),
            popup.width,
            table_width,
        );
        let title = popup_title("Sessions", model.overflow_cue.as_deref(), popup.width);
        let inner = render_modal_frame(frame, popup, title, &self.theme);
        let rows = popup_body_rows(inner, footer.height());
        render_popup_hint_row(frame, rows[0], model.query_line.clone(), &self.theme);

        let mut hit = None;
        if model.options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                crate::runtime::session_picker::SESSION_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            let unhandled = UnhandledPayload::new("session picker");
            let sectioned = SectionedRows::sectioned(
                &model.options,
                model.selected.unwrap_or_default(),
                &self.theme,
                |opt| match &opt.payload {
                    PickerPayload::Session {
                        created_at,
                        title,
                        message_count,
                        agent,
                        ..
                    } => Row::new(vec![
                        // An unknown instant leaves the cell blank: no relative
                        // stamp, and no day head either (the row's section is
                        // `None`).
                        Cell::from(match created_at {
                            Some(instant) => format!(
                                "  {}",
                                crate::runtime::session_picker::relative_timestamp(
                                    *instant, model.now
                                )
                            ),
                            None => String::new(),
                        }),
                        Cell::from(ellipsize(
                            title.as_deref().unwrap_or(""),
                            model.title_budget,
                        )),
                        Cell::from(agent.clone().unwrap_or_default()),
                        Cell::from(message_count.to_string()),
                    ]),
                    other => {
                        unhandled.warn(other);
                        blank_picker_row(4)
                    }
                },
                |opt| match &opt.payload {
                    PickerPayload::Session { created_at, .. } => match created_at {
                        Some(instant) => SessionDay::of(*instant).label(model.today),
                        None => String::new(),
                    },
                    other => {
                        unhandled.warn(other);
                        String::new()
                    }
                },
            );
            let header = Row::new(vec!["When", "Title", "Agent", "Msgs"]);
            let columns = [
                // Wide enough for the longest day header ("Sep 30, 2025", 12
                // cells) on the When column; the session rows carry their
                // two-space indent inside it.
                Constraint::Length(13),
                Constraint::Min(20),
                Constraint::Length(12),
                Constraint::Length(6),
            ];
            let mut scroll = ScrollSurfaceState::default();
            frame.render_stateful_widget(
                ScrollSurface::table(
                    header,
                    sectioned.rows,
                    PickerTableLayout {
                        columns: &columns,
                        spacing: 1,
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

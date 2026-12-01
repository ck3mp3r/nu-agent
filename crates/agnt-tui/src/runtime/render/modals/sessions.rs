use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    widgets::{Cell, Row},
};

use crate::runtime::panels::{
    picker_action_keys, picker_details_height_for_inner_height, popup_title,
};
use crate::runtime::render::frame::{ModalPanelKind, modal_rect_for_panel, popup_body_rows};
use crate::runtime::render::picker_table::{
    PickerTableLayout, blank_picker_row, render_picker_table, rows_with_sections,
};
use crate::runtime::render::{
    PickerFooter, UnhandledPayload, render_empty_state, render_modal_frame, render_popup_hint_row,
};
use crate::runtime::status::format::ellipsize;
use crate::state::PickerPayload;

use super::pickers::LIST_TEXT_INDENT;
use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_session_picker(&self, frame: &mut Frame, area: Rect) {
        let popup = modal_rect_for_panel(area, ModalPanelKind::Sessions);
        let reserved_height =
            picker_details_height_for_inner_height(popup.height.saturating_sub(2));
        let footer_width = popup.width.saturating_sub(2);
        // The table model builds the title cue from its row budget, so the
        // footer height resolves before the model call.
        let footer_text = self.state.picker.active_state().and_then(|picker_state| {
            let options = picker_state.filtered();
            let selected = options.get(picker_state.selection)?;
            match &selected.payload {
                // A session with no recorded title has no cue to show: the fallback
                // label is gone, so an unknown title stays blank.
                PickerPayload::Session { title, .. } => title.clone(),
                _ => None,
            }
        });
        let footer = PickerFooter::measure(
            footer_text.as_deref(),
            LIST_TEXT_INDENT,
            footer_width,
            reserved_height,
        );
        let model = crate::runtime::session_picker::session_picker_table_model(
            &self.state,
            popup.height.saturating_sub(footer.height()),
            popup.width,
        );
        let title = popup_title(
            "Sessions",
            Some(picker_action_keys()),
            model.overflow_cue.as_deref(),
            popup.width,
        );
        let inner = render_modal_frame(frame, popup, title, &self.theme);
        let rows = popup_body_rows(inner, footer.height());
        render_popup_hint_row(frame, rows[0], model.query_line.clone(), &self.theme);

        if model.options.is_empty() {
            render_empty_state(
                frame,
                rows[1],
                crate::runtime::session_picker::SESSION_PICKER_EMPTY_STATE_MESSAGE,
                &self.theme,
            );
        } else {
            let unhandled = UnhandledPayload::new("session picker");
            let sectioned = rows_with_sections(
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
                        Some(instant) => crate::runtime::session_picker::day_header_label(
                            crate::state::session_day(*instant),
                            model.today,
                        ),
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
            render_picker_table(
                frame,
                rows[1],
                header,
                sectioned.rows,
                PickerTableLayout {
                    columns: &columns,
                    spacing: 1,
                },
                sectioned.selected,
                &self.theme,
            );
        }

        // The ladder omits the bottom band when the footer claims no rows.
        if let Some(footer_rect) = rows.get(2) {
            footer.render(frame, *footer_rect, &self.theme);
        }
    }
}

// endregion: --- RuntimeCoordinator

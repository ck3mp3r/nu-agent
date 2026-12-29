//! The idle Ctrl-C quit confirmation: a centered danger-styled card asking for
//! the second press, with the keys that confirm and dismiss it on its hint row.

use ratatui::{Frame, layout::Rect, text::Line, widgets::Paragraph};

use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, modal_rect_for_panel, popup_body_rows,
};
use crate::runtime::render::{render_danger_modal_frame, render_popup_hint_row};
use crate::runtime::status::format::ellipsize;

use crate::runtime::RuntimeCoordinator;

// region:    --- Types

/// The keys legend the card carries on its hint row: the keys that confirm the
/// quit and those that dismiss the card.
const QUIT_CONFIRM_LEGEND: &str = "Enter/y quit · Esc/n cancel";

/// The question the card asks under its legend.
const QUIT_CONFIRM_QUESTION: &str = "Quit the session?";

/// The content rows the card paints: the legend row and the question row.
const QUIT_CONFIRM_CONTENT_ROWS: u16 = 2;

// endregion: --- Types

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_quit_confirm(&self, frame: &mut Frame, area: Rect) {
        let content_height = MODAL_CHROME_ROWS.saturating_add(QUIT_CONFIRM_CONTENT_ROWS);
        let popup = modal_rect_for_panel(area, ModalPanelKind::QuitConfirm, Some(content_height));
        let inner = render_danger_modal_frame(frame, popup, "Quit", &self.theme);
        let rows = popup_body_rows(inner, 0);
        render_popup_hint_row(
            frame,
            rows[0],
            Line::from(ellipsize(QUIT_CONFIRM_LEGEND, usize::from(rows[0].width))),
            &self.theme,
        );
        frame.render_widget(
            Paragraph::new(Line::from(QUIT_CONFIRM_QUESTION)).style(self.theme.input_text),
            rows[1],
        );
    }
}

// endregion: --- RuntimeCoordinator

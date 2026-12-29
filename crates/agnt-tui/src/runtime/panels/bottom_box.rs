use ratatui::{
    layout::Rect,
    text::{Line, Span, Text},
    widgets::Paragraph,
};

use crate::{rendering::theme::TuiTheme, runtime::panels::picker_action_keys};

// region:    --- Types

/// The rows the permission card paints in the composer's box: one line of
/// decision keys, and nothing else.
pub(in crate::runtime) const PERMISSION_CARD_ROWS: u16 = 1;

// endregion: --- Types

// region:    --- Functions

pub(in crate::runtime) fn render_permission_controls(
    frame: &mut ratatui::Frame,
    area: Rect,
    theme: &TuiTheme,
) {
    let decisions = Line::from(vec![
        Span::styled("[a]", theme.status_running),
        Span::styled(" allow once  ", theme.subtle_meta),
        Span::styled("[A]", theme.status_running),
        Span::styled(" allow always  ", theme.subtle_meta),
        Span::styled("[d]", theme.status_failed),
        Span::styled(" deny", theme.status_failed),
    ]);
    let widget = Paragraph::new(Text::from(decisions));
    frame.render_widget(widget, area);
}

/// The title of the inline-slash suggestions popup under the input box.
pub(in crate::runtime) fn inline_slash_title() -> String {
    format!("Commands ({})", picker_action_keys())
}

// endregion: --- Functions

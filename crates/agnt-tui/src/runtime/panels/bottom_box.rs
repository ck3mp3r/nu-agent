use ratatui::{
    layout::Rect,
    text::{Line, Span, Text},
    widgets::Paragraph,
};

use crate::{rendering::theme::TuiTheme, runtime::panels::picker_action_keys};

// region:    --- Functions

pub(in crate::runtime) fn render_permission_controls(
    frame: &mut ratatui::Frame,
    area: Rect,
    theme: &TuiTheme,
) {
    let controls = Line::from(vec![
        Span::styled("[a]", theme.status_running),
        Span::raw(" allow once  "),
        Span::styled("[A]", theme.status_running),
        Span::raw(" allow always  "),
        Span::styled("[d]", theme.status_running),
        Span::raw(" deny"),
    ]);
    let widget = Paragraph::new(Text::from(vec![controls]));
    frame.render_widget(widget, area);
}

/// The title of the inline-slash suggestions popup under the input box.
pub(in crate::runtime) fn inline_slash_title() -> String {
    format!("Commands ({})", picker_action_keys())
}

// endregion: --- Functions

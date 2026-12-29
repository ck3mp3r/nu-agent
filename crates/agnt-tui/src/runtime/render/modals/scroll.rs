use ratatui::{Frame, layout::Rect, text::Text};

use crate::runtime::panels::scroll_panel_title;
use crate::runtime::render::frame::{
    MODAL_CHROME_ROWS, ModalPanelKind, modal_rect_for_panel, modal_width_for_panel,
    popup_content_width, rows_u16,
};
use crate::runtime::render::render_scroll_text_panel;
use crate::state::InfoPanel;
use crate::view::TuiView;

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_info_panel(&mut self, frame: &mut Frame, area: Rect) {
        let Some(panel) = self.state.info_panel else {
            return;
        };

        match panel {
            InfoPanel::Tools => self.render_tools_panel(frame, area),
            InfoPanel::Mcps => self.render_mcp_panel(frame, area),
            InfoPanel::Plugins => self.render_plugins_panel(frame, area),
            InfoPanel::Help | InfoPanel::Status | InfoPanel::Skills => {
                self.render_scroll_panel(frame, area, panel);
            }
        }
    }

    /// The three scroll panels: Help, Status, and Skills. Each paints its
    /// wrapped lines through the shared scroll surface under a one-row position
    /// cue, so the popup is measured from those rows plus the frame and the cue
    /// row.
    pub(super) fn render_scroll_panel(&mut self, frame: &mut Frame, area: Rect, panel: InfoPanel) {
        let kind = info_panel_kind(panel);
        let inner_width = popup_content_width(modal_width_for_panel(area, kind));
        let (title, lines) = match panel {
            InfoPanel::Help => self.theme.help_panel_lines(inner_width),
            InfoPanel::Status => self.state.status_panel_lines(inner_width, &self.theme),
            _ => self
                .state
                .status
                .mcp
                .skills_panel_lines(inner_width, &self.theme),
        };
        let content_height = rows_u16(lines.len()).saturating_add(MODAL_CHROME_ROWS);
        let popup = modal_rect_for_panel(area, kind, Some(content_height));

        // The panel paints its cue on the first inner row, so the surface claims
        // the rows below it and the scroll math counts only those.
        render_scroll_text_panel(
            frame,
            popup,
            scroll_panel_title(title, popup.width),
            Text::from(lines),
            &mut self.state.info_panel_scroll,
            &self.theme,
        );
    }
}

// endregion: --- RuntimeCoordinator

// region:    --- Support

/// The modal kind a panel opens at. The three scroll panels route through
/// `render_scroll_panel`; the other kinds keep their own arms.
fn info_panel_kind(panel: InfoPanel) -> ModalPanelKind {
    match panel {
        InfoPanel::Help => ModalPanelKind::Help,
        InfoPanel::Status => ModalPanelKind::Status,
        InfoPanel::Mcps => ModalPanelKind::Mcps,
        InfoPanel::Plugins => ModalPanelKind::Plugins,
        InfoPanel::Skills => ModalPanelKind::Skills,
        InfoPanel::Tools => ModalPanelKind::Tools,
    }
}

// endregion: --- Support

use ratatui::{Frame, layout::Rect, text::Text};

use crate::runtime::panels::{help_panel_max_scroll, help_panel_overflow_cue, scroll_panel_title};
use crate::runtime::render::frame::{ModalPanelKind, modal_rect_for_panel};
use crate::runtime::render::render_scroll_text_panel;
use crate::state::InfoPanel;
use crate::view::TuiView;

use crate::runtime::RuntimeCoordinator;

// region:    --- RuntimeCoordinator

impl RuntimeCoordinator {
    pub(crate) fn render_info_panel(&self, frame: &mut Frame, area: Rect) {
        let Some(panel) = self.state.info_panel else {
            return;
        };
        let popup = modal_rect_for_panel(
            area,
            match panel {
                InfoPanel::Help => ModalPanelKind::Help,
                InfoPanel::Status => ModalPanelKind::Status,
                InfoPanel::Mcps => ModalPanelKind::Mcps,
                InfoPanel::Plugins => ModalPanelKind::Plugins,
                InfoPanel::Skills => ModalPanelKind::Skills,
                InfoPanel::Tools => ModalPanelKind::Tools,
            },
        );

        match panel {
            InfoPanel::Tools => self.render_tools_panel(frame, popup),
            InfoPanel::Mcps => self.render_mcp_panel(frame, popup),
            InfoPanel::Plugins => self.render_plugins_panel(frame, popup),
            _ => self.render_scroll_panel(frame, popup, panel),
        }
    }

    pub(super) fn render_scroll_panel(&self, frame: &mut Frame, popup: Rect, panel: InfoPanel) {
        let panel_inner_height = popup.height.saturating_sub(2);
        let panel_inner_width = popup.width.saturating_sub(2);
        let (title, lines) = match panel {
            InfoPanel::Help => self.theme.help_panel_lines(panel_inner_width),
            InfoPanel::Status => self.state.status_panel_lines(panel_inner_width),
            InfoPanel::Skills => self.state.status.mcp.skills_panel_lines(panel_inner_width),
            InfoPanel::Mcps => (
                "MCPs",
                // Handled by the dedicated Mcps arm above; empty is never rendered.
                Vec::new(),
            ),
            InfoPanel::Plugins => (
                "Plugins",
                // Handled by the dedicated Plugins arm above; empty is never rendered.
                Vec::new(),
            ),
            InfoPanel::Tools => (
                "Tools",
                // Handled by the dedicated Tools arm above; empty is never rendered.
                Vec::new(),
            ),
        };

        let panel_scroll = self
            .state
            .info_panel_scroll
            .min(help_panel_max_scroll(&lines, panel_inner_height));
        let panel_title = scroll_panel_title(
            title,
            &help_panel_overflow_cue(&lines, panel_inner_height, panel_scroll),
            popup.width,
        );

        render_scroll_text_panel(
            frame,
            popup,
            panel_title,
            Text::from(lines),
            panel_scroll,
            &self.theme,
        );
    }
}

// endregion: --- RuntimeCoordinator

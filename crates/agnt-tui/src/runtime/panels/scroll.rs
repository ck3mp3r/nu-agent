use agnt_render::catalog::panel::{
    SCROLL_CONTROLS_LINE, SKILLS_EMPTY_STATE, SKILLS_HEAD, SKILLS_TITLE,
};
use ratatui::text::Line;

use crate::{
    runtime::panels::{popup_title, wrap_panel_lines},
    state::{DiscoverableSkill, McpSkillsState},
    view::TuiView,
};

// region:    --- Functions

/// Navigation keys every scrollable panel shows in its title.
pub(in crate::runtime) fn scroll_panel_action_keys() -> &'static str {
    SCROLL_CONTROLS_LINE
}

pub(in crate::runtime) fn help_panel_max_scroll(lines: &[Line<'_>], viewport_height: u16) -> usize {
    let visible_rows = viewport_height.max(1) as usize;
    lines.len().saturating_sub(visible_rows)
}

pub(in crate::runtime) fn help_panel_overflow_cue(
    lines: &[Line<'_>],
    viewport_height: u16,
    scroll: usize,
) -> String {
    let keys = scroll_panel_action_keys();
    let visible_rows = viewport_height.max(1) as usize;
    let total_rows = lines.len();
    if total_rows <= visible_rows {
        return keys.to_string();
    }

    let max_scroll = total_rows.saturating_sub(visible_rows);
    let current = scroll.min(max_scroll);
    let start = current.saturating_add(1);
    let end = current.saturating_add(visible_rows).min(total_rows);
    format!("{keys} · {start}-{end} / {total_rows}")
}

/// The scroll-panel title (Help/Status/Skills): the panel label with its
/// position cue and no keys hint.
pub(in crate::runtime) fn scroll_panel_title(base: &str, cue: &str, popup_width: u16) -> String {
    popup_title(base, None, Some(cue), popup_width)
}

impl McpSkillsState {
    /// The Skills panel's title and rows: what discovery reported, wrapped to the
    /// panel's width.
    pub(crate) fn skills_panel_lines(&self, width: u16) -> (&'static str, Vec<Line<'static>>) {
        if self.skills_discovery_failed() {
            return (
                SKILLS_TITLE,
                wrap_panel_lines(
                    vec![Line::from(
                        "Skills discovery unavailable. Showing no skills.",
                    )],
                    width,
                ),
            );
        }

        if self.discoverable_skills().is_empty() {
            return (
                SKILLS_TITLE,
                wrap_panel_lines(vec![Line::from(SKILLS_EMPTY_STATE)], width),
            );
        }

        let mut lines = vec![Line::from(SKILLS_HEAD)];
        lines.extend(
            self.discoverable_skills()
                .iter()
                .filter_map(TuiView::list_row),
        );
        (SKILLS_TITLE, wrap_panel_lines(lines, width))
    }
}

// endregion: --- Functions

// region:    --- TuiView

impl TuiView for DiscoverableSkill {
    fn list_row(&self) -> Option<Line<'static>> {
        let suffix = self
            .description
            .as_ref()
            .map(|desc| format!(" — {desc}"))
            .unwrap_or_default();
        Some(Line::from(format!(
            "- {} ({}){suffix}",
            self.name, self.source
        )))
    }
}

// endregion: --- TuiView

use agnt_render::catalog::panel::{
    SCROLL_CONTROLS_LINE, SKILLS_EMPTY_STATE, SKILLS_HEAD, SKILLS_TITLE,
};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::{
    rendering::theme::TuiTheme,
    runtime::{
        panels::{popup_title, wrap_panel_lines},
        status::format::ellipsize,
    },
    state::{DiscoverableSkill, McpSkillsState},
    view::TuiView,
};

// region:    --- Functions

/// Navigation keys every scrollable panel shows in its cue row.
pub(in crate::runtime) fn scroll_panel_action_keys() -> &'static str {
    SCROLL_CONTROLS_LINE
}

pub(in crate::runtime) fn help_panel_max_scroll(lines: &[Line<'_>], viewport_height: u16) -> usize {
    let visible_rows = viewport_height.max(1) as usize;
    lines.len().saturating_sub(visible_rows)
}

/// The cue row a scroll panel paints on its first inner row, bounded to
/// `row_width` cells: the keys hint with the position tail while both fit, the
/// position tail alone while only the numbers fit — the numbers are the part
/// worth keeping — and the tail ellipsized when the row is narrower than it.
pub(in crate::runtime) fn scroll_panel_cue_row(
    content_rows: usize,
    viewport_height: u16,
    scroll: usize,
    row_width: u16,
) -> String {
    let width = usize::from(row_width);
    let keys = scroll_panel_action_keys();
    let Some(position) = help_panel_position(content_rows, viewport_height, scroll) else {
        return ellipsize(keys, width);
    };
    let full = format!("{keys} · {position}");
    if UnicodeWidthStr::width(full.as_str()) <= width {
        return full;
    }
    if UnicodeWidthStr::width(position.as_str()) <= width {
        return position;
    }
    ellipsize(&position, width)
}

/// The scroll-panel title (Help/Status/Skills): the panel label alone. The
/// position cue rides a row inside the popup, so it cannot clip with the title.
pub(in crate::runtime) fn scroll_panel_title(base: &str, popup_width: u16) -> String {
    popup_title(base, None, popup_width)
}

impl McpSkillsState {
    /// The Skills panel's title and rows: what discovery reported, wrapped to the
    /// panel's width. A blank row separates each pair of consecutive items.
    pub(crate) fn skills_panel_lines(
        &self,
        width: u16,
        theme: &TuiTheme,
    ) -> (&'static str, Vec<Line<'static>>) {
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
        let items = self
            .discoverable_skills()
            .iter()
            .filter_map(|skill| skill.list_row(theme));
        for (index, item) in items.enumerate() {
            if index > 0 {
                lines.push(Line::default());
            }
            lines.push(item);
        }
        (SKILLS_TITLE, wrap_panel_lines(lines, width))
    }
}

// endregion: --- Functions

// region:    --- TuiView

impl TuiView for DiscoverableSkill {
    fn list_row(&self, theme: &TuiTheme) -> Option<Line<'static>> {
        let mut spans = vec![
            Span::raw("- "),
            Span::styled(self.name.clone(), theme.picker_section_header),
            Span::raw(" "),
            Span::styled(format!("({})", self.source), theme.subtle_meta),
        ];
        if let Some(description) = self.description.as_ref() {
            spans.push(Span::raw(" — "));
            spans.push(Span::styled(description.clone(), theme.tool_meta));
        }
        Some(Line::from(spans))
    }
}

// endregion: --- TuiView

// region:    --- Support

/// The scroll position tail `'{start}-{end} / {total}'`, or `None` while the
/// content fits the viewport.
fn help_panel_position(content_rows: usize, viewport_height: u16, scroll: usize) -> Option<String> {
    let visible_rows = viewport_height.max(1) as usize;
    let total_rows = content_rows;
    if total_rows <= visible_rows {
        return None;
    }

    let max_scroll = total_rows.saturating_sub(visible_rows);
    let current = scroll.min(max_scroll);
    let start = current.saturating_add(1);
    let end = current.saturating_add(visible_rows).min(total_rows);
    Some(format!("{start}-{end} / {total_rows}"))
}

// endregion: --- Support

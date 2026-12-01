use ratatui::text::Line;

use crate::{
    runtime::panels::{popup_title, wrap_panel_lines},
    state::AppState,
};

// region:    --- Functions

/// Navigation keys every scrollable panel shows in its title.
pub(in crate::runtime) fn scroll_panel_action_keys() -> &'static str {
    "↑/↓ · PgUp/PgDn · Esc"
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

pub(crate) fn skills_panel_lines(
    state: &AppState,
    width: u16,
) -> (&'static str, Vec<Line<'static>>) {
    if state.status.mcp.skills_discovery_failed() {
        return (
            "Skills",
            wrap_panel_lines(
                vec![Line::from(
                    "Skills discovery unavailable. Showing no skills.",
                )],
                width,
            ),
        );
    }

    if state.status.mcp.discoverable_skills().is_empty() {
        return (
            "Skills",
            wrap_panel_lines(vec![Line::from("No discoverable skills available.")], width),
        );
    }

    let mut lines = vec![Line::from("Discoverable skills")];
    lines.extend(state.status.mcp.discoverable_skills().iter().map(|skill| {
        let suffix = skill
            .description
            .as_ref()
            .map(|desc| format!(" — {desc}"))
            .unwrap_or_default();
        Line::from(format!("- {} ({}){suffix}", skill.name, skill.source))
    }));
    ("Skills", wrap_panel_lines(lines, width))
}

// endregion: --- Functions

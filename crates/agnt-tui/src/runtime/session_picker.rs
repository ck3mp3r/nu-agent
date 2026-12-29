use agnt_render::catalog::SessionDay;
use agnt_render::catalog::picker::SESSION_EMPTY_STATE;
use ratatui::text::Line;

use crate::runtime::panels::picker_query_hint_line;
use crate::runtime::render::frame::popup_content_width;
use crate::state::{PickerContainer, PickerOption};
use crate::view::TuiView;

pub(super) const SESSION_PICKER_EMPTY_STATE_MESSAGE: &str = SESSION_EMPTY_STATE;

/// The session table's data: the rows the picker table walks, the budgets its
/// cells render with, and the clock its relative stamps and day heads read.
pub(super) struct SessionPickerTableModel {
    pub query_line: Line<'static>,
    pub options: Vec<PickerOption>,
    pub title_budget: usize,
    pub now: chrono::DateTime<chrono::Utc>,
    pub today: SessionDay,
    /// The index of the selected option in `options`.
    pub selected: Option<usize>,
    pub overflow_cue: Option<String>,
}

impl PickerContainer {
    /// The session picker's table model at the popup's height and width, and the
    /// width the table's cell budgets resolve against: the option rows, the cell
    /// budgets, the selected option's index, and the cue that says how many
    /// sessions the window hides.
    pub(super) fn session_picker_table_model(
        &self,
        popup_height: u16,
        popup_width: u16,
        table_width: u16,
    ) -> SessionPickerTableModel {
        let inner_height = popup_height.saturating_sub(2) as usize;
        let query_height: usize = 1;
        let header_height: usize = 1;
        let available_rows = inner_height
            .saturating_sub(query_height)
            .saturating_sub(header_height);
        // When + Agent + Msgs columns, their spacing, and the selection column.
        let title_budget = table_width.saturating_sub(38) as usize;
        let now = chrono::Utc::now();
        let today = SessionDay::of(now);

        let Some(picker_state) = self.active_state() else {
            return SessionPickerTableModel {
                query_line: Line::from(String::new()),
                options: Vec::new(),
                title_budget,
                now,
                today,
                selected: None,
                overflow_cue: None,
            };
        };
        let options = picker_state.filtered();
        let total = options.len();

        // Head rows consume table rows, so the number of session rows that fit is
        // the available height minus one row per day group.
        let head_rows = options.section_head_count();
        let visible_session_rows = available_rows.saturating_sub(head_rows);
        let overflow_cue = if total > visible_session_rows {
            Some(format!("{visible_session_rows} of {total}"))
        } else {
            None
        };

        SessionPickerTableModel {
            // The hint row it feeds spans the popup's content width.
            query_line: Line::from(picker_query_hint_line(
                &picker_state.query,
                popup_content_width(popup_width),
            )),
            selected: (!options.is_empty()).then_some(picker_state.selection),
            options,
            title_budget,
            now,
            today,
            overflow_cue,
        }
    }
}

pub(super) fn relative_timestamp(
    timestamp: chrono::DateTime<chrono::Utc>,
    now: chrono::DateTime<chrono::Utc>,
) -> String {
    let duration = now.signed_duration_since(timestamp);
    let seconds = duration.num_seconds();

    if seconds < 60 {
        format!("{seconds}s ago")
    } else if seconds < 3600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86400 {
        format!("{}h ago", seconds / 3600)
    } else if seconds < 604800 {
        format!("{}d ago", seconds / 86400)
    } else if seconds < 2592000 {
        format!("{}w ago", seconds / 604800)
    } else if seconds < 31536000 {
        format!("{}mo ago", seconds / 2592000)
    } else {
        format!("{}y ago", seconds / 31536000)
    }
}

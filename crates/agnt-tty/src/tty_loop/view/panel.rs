//! The info panel's rows: the table its kind draws, in the composer's place.
//!
//! One composition serves every panel, and the kind's own read decides which table it is:
//! `/mcp`, `/plugins`, and `/tools` draw their interactive tables with the row the
//! highlight covers marked, `/skills` draws its catalog, `/help` draws the loop's own
//! commands and keys, and `/status` draws the session's facts. What every kind has in
//! common is the place — the panel stands where the composer would, because it takes the
//! keys the composer would otherwise take.

// region:    --- Modules

use crate::tty_loop::LoopPaint;
use crate::tty_loop::model::{LoopModel, PanelData, PanelState};
use crate::view::TtyView;

use super::{view_help, view_status_block};

// endregion: --- Modules

// region:    --- Functions

/// The panel's rows at `columns`.
///
/// The filter and the highlight ride to the drawer as the panel's own state, so a table
/// that marks its rows reads them from one place and never re-derives them from the data
/// it was handed.
pub(crate) fn view_panel(
    panel: &PanelState,
    model: &LoopModel,
    columns: u16,
    paint: &LoopPaint,
) -> Vec<String> {
    let width = usize::from(columns);
    let filter = panel.filter();
    let selected = panel.selected();
    match panel.data() {
        PanelData::Help => view_help(&model.command_rows(), paint),
        PanelData::Status(facts) => view_status_block(facts, model.composer().locked(), paint),
        PanelData::Skills(skills) => skills.panel_rows(filter, selected, width, paint),
        PanelData::Mcp(_) => panel
            .visible_servers()
            .panel_rows(filter, selected, width, paint),
        PanelData::Plugins(_) => panel
            .visible_plugins()
            .panel_rows(filter, selected, width, paint),
        PanelData::Tools(_) => panel
            .visible_tools()
            .panel_rows(filter, selected, width, paint),
    }
}

// endregion: --- Functions

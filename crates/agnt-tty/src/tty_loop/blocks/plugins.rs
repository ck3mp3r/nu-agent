//! The `/plugins` panel: the Plugins table, the highlighted plugin's details, and the
//! controls line the panel carries — painted in the composer's place.
//!
//! A plugin is one row: its name, the version it declares or the `—` a skipped one
//! carries instead, and the disposition the host gave it. A skipped plugin's whole
//! row wears the error style, so it reads apart from a running one at a glance.
//! The details are the panel's lines for one plugin — its identity with the
//! disposition, then what it declares, or the failure that stopped it.
//!
//! The panel's rows answer two keys and no more — the highlight and the filter — and
//! `Enter` or `Space` is no press on a read-only table: nothing in it may change, so the
//! row a press covers is the one the details follow.

use agnt_render::catalog::panel::{
    DECLARED_NONE, PLUGIN_LOADED, PLUGIN_SKIPPED, PLUGINS_CONTROLS_LINE, PLUGINS_HEADER,
    PLUGINS_TITLE,
};
use agnt_render::transcript::ir::{ContentLine, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::facts::PluginCell;
use crate::view::TtyView;

use super::table::{self, RowPlan};

// region:    --- Types

/// The name column's floor, as the TUI's table states it.
const NAME_MIN: usize = 10;

/// The `Version` column's width: the TUI's table states six cells, and its own header
/// word is one wider than that, so this surface takes the wider floor to print the word
/// whole instead of clipping it.
const VERSION: usize = 7;

/// The `State` column's floor, as the TUI's table states it.
const STATE_MIN: usize = 12;

// endregion: --- Types

// region:    --- TtyView

impl TtyView for [&PluginCell] {
    /// The `/plugins` panel: the panel's title with its controls line or the query line,
    /// the column names, one row per plugin with the highlighted one marked, and the
    /// highlighted plugin's details under them.
    fn panel_rows(
        &self,
        filter: &str,
        selected: Option<usize>,
        width: usize,
        paint: &LoopPaint,
    ) -> Vec<String> {
        let plan = plan(width.saturating_sub(table::MARKER_WIDTH));
        let mut rows = Vec::with_capacity(self.len() + 5);
        rows.push(painted(
            &table::head(PLUGINS_TITLE, PLUGINS_CONTROLS_LINE, filter, width),
            StyleHint::Muted,
            paint,
        ));
        rows.push(painted(
            &table::marked(&header(&plan), table::PLAIN),
            StyleHint::Muted,
            paint,
        ));
        rows.extend(self.iter().copied().enumerate().map(|(index, cell)| {
            let marker = if selected == Some(index) {
                table::HIGHLIGHT
            } else {
                table::PLAIN
            };
            row(cell, marker, &plan, paint)
        }));
        if let Some(cell) = selected.and_then(|index| self.get(index)) {
            rows.push(String::new());
            rows.extend(
                details(cell, width)
                    .into_iter()
                    .map(|line| painted(&line, StyleHint::Normal, paint)),
            );
        }
        rows
    }
}

// endregion: --- TtyView

// region:    --- Support

/// The columns the table paints at `width`: the full three-column table when the
/// paint width holds every floor, the name and the state when it loses the
/// version's column, and the name alone below that.
fn plan(width: usize) -> RowPlan {
    RowPlan::resolve(width, NAME_MIN, VERSION, STATE_MIN)
        .unwrap_or_else(|| RowPlan::name_only(width))
}

/// The column names over the cells they name.
fn header(plan: &RowPlan) -> String {
    let mut cells = vec![table::cell(PLUGINS_HEADER[0], plan.name)];
    if let Some(version) = plan.middle {
        cells.push(table::cell(PLUGINS_HEADER[1], version));
    }
    if let Some(state) = plan.last {
        cells.push(table::cell(PLUGINS_HEADER[2], state));
    }
    table::row(&cells)
}

/// One plugin's row: its name, its version, and its disposition — a skipped plugin
/// in the error style, the way the panel draws the row that names it. The row opens on
/// the marker the highlight gives it.
fn row(cell: &PluginCell, marker: &str, plan: &RowPlan, paint: &LoopPaint) -> String {
    let (name, version, disposition, ink) = cells(cell);
    let mut texts = vec![table::cell(name, plan.name)];
    if let Some(width) = plan.middle {
        texts.push(table::cell(version, width));
    }
    if let Some(width) = plan.last {
        texts.push(table::cell(disposition, width));
    }
    painted(&table::marked(&table::row(&texts), marker), ink, paint)
}

/// The details the panel paints for one plugin, head first: its identity row, and
/// then what it declares — or, for a plugin the host skipped, the error that stopped
/// it.
fn details(cell: &PluginCell, width: usize) -> Vec<String> {
    let (name, version, disposition, _) = cells(cell);
    let mut lines = vec![format!("Plugin: {name} ({disposition})")];
    match cell {
        PluginCell::Loaded {
            capabilities,
            tools,
            commands,
            ..
        } => {
            lines.push(format!("Version: {version}"));
            lines.push(format!(
                "Capabilities: {}",
                declared(capabilities.iter().map(|capability| capability.as_str()))
            ));
            lines.push(format!(
                "Tools: {}",
                declared(tools.iter().map(String::as_str))
            ));
            lines.push(format!(
                "Commands: {}",
                declared(commands.iter().map(|command| command.name.as_str()))
            ));
        }
        PluginCell::Skipped { error, .. } => {
            let reason = if error.is_empty() {
                DECLARED_NONE
            } else {
                error.as_str()
            };
            lines.push(format!("Error: {reason}"));
        }
    }
    table::details(&lines, width)
}

/// One plugin's row cells and the ink the row wears: the identity, the version it
/// declares or the dash, and the disposition the host gave it.
fn cells(cell: &PluginCell) -> (&str, &str, &'static str, StyleHint) {
    match cell {
        PluginCell::Loaded { name, version, .. } => (
            name,
            declared_cell(version),
            PLUGIN_LOADED,
            StyleHint::Normal,
        ),
        PluginCell::Skipped { name, .. } => (name, DECLARED_NONE, PLUGIN_SKIPPED, StyleHint::Error),
    }
}

/// A cell's text for a value the manifest may leave empty: the value, or a dash
/// when the plugin declares none — a skipped plugin declares nothing.
fn declared_cell(value: &str) -> &str {
    if value.is_empty() {
        DECLARED_NONE
    } else {
        value
    }
}

/// What a list the plugin declares reads as: its items comma-separated, or a dash
/// when it declares none.
fn declared<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let joined = items.collect::<Vec<_>>().join(", ");
    if joined.is_empty() {
        DECLARED_NONE.to_string()
    } else {
        joined
    }
}

/// One row painted in `hint`: the seam decides the bytes, and a colours-off paint
/// is the text alone.
fn painted(row: &str, hint: StyleHint, paint: &LoopPaint) -> String {
    ContentLine::single(row.to_string(), hint).styled_line(paint.use_color, &paint.theme)
}

// endregion: --- Support

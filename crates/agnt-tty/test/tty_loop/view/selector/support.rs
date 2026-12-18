//! The picker tables' shared fixtures: the cells each table's goldens are measured
//! with, and the options the block draws.

use agnt_render::catalog::SessionDay;

use crate::tty_loop::selector::SelectorOption;

use super::super::support::NOW;

// region:    --- Fixtures

/// The MODEL column at the model table's golden width: the paint width less the marker and
/// the four fact and marker cells, and the one-cell gap between each pair of columns.
const MODEL_COLUMN: usize = 30;

/// The CTX and PRICE columns, as the TUI's table lays them out.
const CONTEXT_COLUMN: usize = 6;
const PRICE_COLUMN: usize = 16;

/// The persona table's columns at the goldens' 80-column paint width: the two `Min`
/// columns share what the active mark and the gaps leave, and the Description column's
/// floor takes its twenty first.
const AGENT_NAME_COLUMN: usize = 38;
const AGENT_DESCRIPTION_COLUMN: usize = 37;

/// The clock the session goldens group their days against.
pub(super) fn today() -> SessionDay {
    SessionDay::at(NOW)
}

/// The day `days` days before the golden clock: a row stamped on it groups under a head
/// of its own.
pub(super) fn day_before(days: u128) -> SessionDay {
    SessionDay::at(NOW - days * 86_400_000)
}

/// The head an earlier day of the current year draws, spelled here rather than by the
/// block's own derivation.
pub(super) fn day_label_before(days: i64) -> String {
    let millis = i64::try_from(NOW).unwrap_or_default() - days * 86_400_000;
    chrono::DateTime::from_timestamp_millis(millis)
        .unwrap_or_default()
        .with_timezone(&chrono::Local)
        .date_naive()
        .format("%b %d")
        .to_string()
}

/// One model row's bytes at [`TABLE`]: the identity one step in and padded to its
/// column, the facts right-aligned in theirs, and the two markers one cell each. A
/// row's trailing blanks are cut.
pub(super) fn table_row(
    identity: &str,
    ctx: &str,
    price: &str,
    active: &str,
    configured: &str,
) -> String {
    format!(
        "{:<MODEL_COLUMN$} {:>CONTEXT_COLUMN$} {:>PRICE_COLUMN$} {active} {configured}",
        format!("  {identity}"),
        ctx,
        price
    )
    .trim_end()
    .to_string()
}

/// The model table's column names over the cells they name.
pub(super) fn model_header() -> String {
    format!(
        "  {:<MODEL_COLUMN$} {:>CONTEXT_COLUMN$} {:>PRICE_COLUMN$}",
        "MODEL", "CTX", "PRICE"
    )
    .trim_end()
    .to_string()
}

/// The model footer: the selected identity on the row the block closes with, one step in
/// under the marker.
pub(super) fn model_footer(identity: &str) -> String {
    format!("    {identity}")
}

/// One persona row's bytes: the name and the description padded to their columns, then
/// the active mark. A row's trailing blanks are cut.
pub(super) fn agent_row(name: &str, description: &str, active: &str) -> String {
    format!(
        "{:<AGENT_NAME_COLUMN$} {:<AGENT_DESCRIPTION_COLUMN$} {active}",
        name, description
    )
    .trim_end()
    .to_string()
}

/// The persona table's column names over the cells they name.
pub(super) fn agent_header() -> String {
    format!(
        "  {:<AGENT_NAME_COLUMN$} {:<AGENT_DESCRIPTION_COLUMN$} A",
        "Agent", "Description"
    )
}

/// One persona row: the name it confirms, and the sentence its Description cell draws.
pub(super) fn agent_option(name: &str, description: Option<&str>) -> SelectorOption {
    SelectorOption::agent(name, description.unwrap_or_default())
}

/// One session row: the id it confirms, the day it groups under, and the title the store
/// holds.
pub(super) fn session_option(
    id: &str,
    day: Option<SessionDay>,
    title: Option<&str>,
) -> SelectorOption {
    SelectorOption::session(id, day, title.map(str::to_string))
}

/// One single-column row: the value it confirms and the word its column draws.
pub(super) fn cell_option(name: &str, display: &str) -> SelectorOption {
    SelectorOption::cell(name, display)
}

// endregion:  --- Fixtures

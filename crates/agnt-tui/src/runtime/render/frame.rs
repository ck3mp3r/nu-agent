use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::layout::{Constraint, Direction, Flex, Layout, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModalPanelKind {
    CommandPalette,
    Help,
    Status,
    Mcps,
    Plugins,
    Skills,
    Models,
    ModelLevels,
    Agents,
    Sessions,
    Themes,
    Tools,
    QuitConfirm,
}

pub(crate) fn modal_rect_for_panel(
    area: Rect,
    panel: ModalPanelKind,
    content_height: Option<u16>,
) -> Rect {
    let (min_w, max_w, min_h, max_h) = modal_caps(panel);
    let popup_width = area
        .width
        .clamp(min_w.min(area.width), max_w.min(area.width));
    let popup_height = content_height
        .unwrap_or(max_h)
        .clamp(min_h.min(area.height), max_h.min(area.height));
    Rect {
        x: area
            .x
            .saturating_add(area.width.saturating_sub(popup_width) / 2),
        y: area
            .y
            .saturating_add(area.height.saturating_sub(popup_height) / 2),
        width: popup_width,
        height: popup_height,
    }
}

/// The popup width a panel kind resolves to in `area`: its table's columns
/// clamped to the screen. Width never depends on the content, so a surface that
/// must measure its wrapped content first reads the width here.
pub(crate) fn modal_width_for_panel(area: Rect, panel: ModalPanelKind) -> u16 {
    let (min_w, max_w, _, _) = modal_caps(panel);
    area.width
        .clamp(min_w.min(area.width), max_w.min(area.width))
}

/// The rows a modal popup spends on its own frame before any content: the top
/// and bottom border rows and the one-row hint band every arm paints under the
/// top border.
pub(crate) const MODAL_CHROME_ROWS: u16 = 3;

/// The columns a centered popup keeps empty between its border and its content,
/// on each side: every popup's text and tables start one column further in than
/// the border row.
pub(crate) const POPUP_CONTENT_INSET: u16 = 1;

/// The content width a popup of `popup_width` columns resolves to: the columns
/// between its two border columns, less [`POPUP_CONTENT_INSET`] on each side.
/// The one source every budget site reads, before and after the popup rect
/// exists.
pub(crate) fn popup_content_width(popup_width: u16) -> u16 {
    popup_width
        .saturating_sub(2)
        .saturating_sub(POPUP_CONTENT_INSET.saturating_mul(2))
}

/// The content rect of `popup`: the area inside its border, inset by
/// [`POPUP_CONTENT_INSET`] columns on each side — the rect `render_modal_frame`
/// returns for the same popup, resolved before the frame draws.
pub(crate) fn popup_content_rect(popup: Rect) -> Rect {
    let inner = popup.inner(ratatui::layout::Margin {
        vertical: 1,
        horizontal: 1,
    });
    Rect {
        x: inner.x.saturating_add(POPUP_CONTENT_INSET),
        width: popup_content_width(popup.width),
        ..inner
    }
}

/// The rows a picker table spends on its header row.
pub(crate) const TABLE_HEADER_ROWS: u16 = 1;

/// The body row a windowed panel table keeps in hand beyond its header: the
/// MCP, Plugins, and Tools table models count the rows that fit as their table
/// height less the header and one further row, so a content-measured popup
/// asks for that row too.
pub(crate) const TABLE_WINDOW_SPARE_ROWS: u16 = 1;

/// A row count as the `u16` the rect math works in, saturating past `u16::MAX`.
pub(crate) fn rows_u16(rows: usize) -> u16 {
    u16::try_from(rows).unwrap_or(u16::MAX)
}

/// The width and height caps a panel kind's popup resolves in: `(min_w, max_w,
/// min_h, max_h)`.
fn modal_caps(panel: ModalPanelKind) -> (u16, u16, u16, u16) {
    match panel {
        ModalPanelKind::CommandPalette => (20, 48, 5, 10),
        ModalPanelKind::Help => (72, 112, 18, 34),
        ModalPanelKind::Status => (42, 72, 8, 14),
        ModalPanelKind::Models => (60, 80, 10, 20),
        ModalPanelKind::ModelLevels => (30, 44, 6, 12),
        ModalPanelKind::Mcps | ModalPanelKind::Plugins | ModalPanelKind::Tools => (56, 72, 10, 20),
        ModalPanelKind::Skills | ModalPanelKind::Agents | ModalPanelKind::Sessions => {
            (56, 90, 10, 20)
        }
        ModalPanelKind::Themes => (28, 32, 8, 12),
        ModalPanelKind::QuitConfirm => (34, 48, 5, 5),
    }
}

/// Resolved widths of a table's data columns, in display cells.
///
/// Replicates the two-stage split `ratatui` performs for a picker table: the
/// selection column is carved out first, then the column constraints are laid
/// out over the remainder with the table's flex and column spacing. Callable
/// from the runtime panels as well as this module so a table's cell budgets
/// come from the constraints the solver resolves.
pub(crate) fn picker_column_budgets(
    table_width: u16,
    selection_width: u16,
    spacing: u16,
    columns: &[Constraint],
) -> Vec<usize> {
    let [_selection_area, columns_area] =
        Layout::horizontal([Constraint::Length(selection_width), Constraint::Fill(0)])
            .areas(Rect::new(0, 0, table_width, 1));
    Layout::horizontal(columns)
        .flex(Flex::Start)
        .spacing(spacing)
        .split(columns_area)
        .iter()
        .map(|rect| usize::from(rect.width))
        .collect()
}

/// Split a popup's inner area into its render ladder: the one-row hint band on
/// top, the body underneath, and — only when `bottom_rows` is non-zero — a
/// bottom band of exactly `bottom_rows` rows pinned to the inner area's last
/// row.
///
/// A popup without a footer passes zero and hands every remaining row to the
/// body, so the body rect is the same Rect a two-row ladder produces.
pub(super) fn popup_body_rows(inner: Rect, bottom_rows: u16) -> Rc<[Rect]> {
    let mut constraints = vec![Constraint::Length(1), Constraint::Min(0)];
    if bottom_rows > 0 {
        constraints.push(Constraint::Length(bottom_rows));
    }
    Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(inner)
}

pub(crate) fn current_time_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

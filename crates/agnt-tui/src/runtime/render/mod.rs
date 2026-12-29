use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Text},
    widgets::Paragraph,
};

use crate::rendering::{
    chrome::{Chrome, ContainerBorder},
    theme::TuiTheme,
};

use crate::runtime::panels::scroll_panel_cue_row;

use self::frame::{POPUP_CONTENT_INSET, popup_body_rows};

pub(super) fn render_scroll_text_panel(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<Line<'static>>,
    lines: Text<'static>,
    scroll: &mut ScrollSurfaceState,
    theme: &TuiTheme,
) {
    let inner = render_modal_frame(frame, area, title, theme);
    let rows = popup_body_rows(inner, 0);
    let content_rows = lines.lines.len();
    let surface = ScrollSurface::lines(lines.lines, theme);
    frame.render_stateful_widget(surface, rows[1], scroll);
    let cue = scroll_panel_cue_row(content_rows, rows[1].height, scroll.offset(), rows[0].width);
    render_popup_hint_row(frame, rows[0], Line::from(cue), theme);
}

pub(super) fn render_modal_frame(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<Line<'static>>,
    theme: &TuiTheme,
) -> Rect {
    render_popup_frame(
        frame,
        area,
        title,
        theme,
        theme.subtle_meta,
        Backdrop::Screen,
    )
}

/// Draw the shared popup frame over one region: only `backdrop` dims, so a list
/// that sits over the transcript leaves the composer under it at full contrast.
pub(super) fn render_modal_frame_over(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<Line<'static>>,
    theme: &TuiTheme,
    backdrop: Rect,
) -> Rect {
    render_popup_frame(
        frame,
        area,
        title,
        theme,
        theme.subtle_meta,
        Backdrop::Region(backdrop),
    )
}

/// Draw the centered popup frame a destructive confirmation wears: the same
/// frame as [`render_modal_frame`], with its border rules and its title in the
/// theme's danger ink.
pub(super) fn render_danger_modal_frame(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<Line<'static>>,
    theme: &TuiTheme,
) -> Rect {
    render_popup_frame(frame, area, title, theme, theme.danger(), Backdrop::Screen)
}

/// The region a popup frame dims before it draws.
#[derive(Debug, Clone, Copy)]
enum Backdrop {
    /// Every cell of the screen outside the popup: a centered popup dims the
    /// whole screen behind it.
    Screen,
    /// Only this rect: a list drawn over the transcript dims the transcript
    /// alone, so the composer under it keeps full contrast.
    Region(Rect),
}

/// One popup frame: the backdrop outside it, the cleared and filled rect inside
/// its border, and the frame's ink on the rules and the title.
fn render_popup_frame(
    frame: &mut Frame,
    area: Rect,
    title: impl Into<Line<'static>>,
    theme: &TuiTheme,
    ink: Style,
    backdrop: Backdrop,
) -> Rect {
    match backdrop {
        Backdrop::Screen => paint_popup_backdrop(frame, area, theme.popup_backdrop()),
        Backdrop::Region(region) => paint_dim_region(frame, region, theme.popup_backdrop()),
    }
    Chrome::default()
        .with_clear(true)
        .with_bg(Style::default().bg(theme.base))
        .with_border(ContainerBorder::Rounded)
        .with_border_style(ink)
        .with_content_inset(POPUP_CONTENT_INSET)
        .with_title(title)
        .with_title_style(ink)
        .draw(frame, area)
}

/// Dim one rect of the screen and nothing else: the transcript, under a list
/// that is not modal, so the composer below it keeps full contrast. Paint it
/// before the popup frame renders, like the screen backdrop.
fn paint_dim_region(frame: &mut Frame, region: Rect, style: Style) {
    let region = region.intersection(frame.area());
    frame.buffer_mut().set_style(region, style);
}

/// Dim every cell of the screen outside `popup`, so a centered popup draws
/// over a dimmed layer instead of a full-contrast one. Paint it before the
/// popup frame renders; a popup as large as the screen dims nothing.
fn paint_popup_backdrop(frame: &mut Frame, popup: Rect, style: Style) {
    let screen = frame.area();
    let bands = [
        Rect::new(
            screen.x,
            screen.y,
            screen.width,
            popup.y.saturating_sub(screen.y),
        ),
        Rect::new(
            screen.x,
            popup.bottom(),
            screen.width,
            screen.bottom().saturating_sub(popup.bottom()),
        ),
        Rect::new(
            screen.x,
            popup.y,
            popup.x.saturating_sub(screen.x),
            popup.height,
        ),
        Rect::new(
            popup.right(),
            popup.y,
            screen.right().saturating_sub(popup.right()),
            popup.height,
        ),
    ];
    let buf = frame.buffer_mut();
    for band in bands {
        buf.set_style(band, style);
    }
}

/// Render a popup's one-row hint band: the line at the rect's first row in the
/// popup's meta style, with no background.
///
/// Every popup opens with one such row — the picker's query line, the MCPs
/// controls line, the themes prompt — so the band is one component.
pub(super) fn render_popup_hint_row(
    frame: &mut Frame,
    rect: Rect,
    line: Line<'static>,
    theme: &TuiTheme,
) {
    frame.render_widget(Paragraph::new(line).style(theme.subtle_meta), rect);
}

/// Render a popup's empty-state message: one plain line at the rect's first row
/// in the popup's meta foreground, with no background and no bold.
///
/// Every picker paints its "nothing to pick" message this way, so the empty and
/// filled states share one text surface.
pub(super) fn render_empty_state(frame: &mut Frame, rect: Rect, message: &str, theme: &TuiTheme) {
    frame.render_widget(
        Paragraph::new(Line::from(message.to_string())).style(theme.tool_meta),
        rect,
    );
}

/// Paint the user rail's gutter cells on one buffer row: the `╎` marker slot
/// plus its trailing blank, in the user lane's prefix style — the same span the
/// message widget renders on every row of a user turn. The user background box
/// is taller than the turn: the gap rows that bleed `row_user_bg` and the
/// queued stack's padding rows sit inside the box, so they paint this slot to
/// keep the rail continuous down the whole box.
pub(crate) fn paint_user_rail_row(
    buf: &mut ratatui::buffer::Buffer,
    y: u16,
    width: usize,
    theme: &TuiTheme,
) {
    if y >= buf.area.bottom() {
        return;
    }
    let width = u16::try_from(width).unwrap_or(u16::MAX).min(buf.area.width);
    buf.set_stringn(
        buf.area.left(),
        y,
        "╎ ",
        usize::from(width),
        theme.lane_prefix_user,
    );
}

pub(crate) mod bottom_box;
pub(crate) mod clock_cells;
pub(super) mod frame;
mod modals;
mod picker_footer;
mod picker_table;
mod row_cache;
mod scroll_surface;
mod stats;
mod unhandled_payload;

pub(crate) use frame::current_time_millis;
pub(crate) use picker_footer::PickerFooter;
pub(crate) use unhandled_payload::UnhandledPayload;
pub(crate) mod transcript;
pub(crate) use row_cache::RowCache;
pub(crate) use scroll_surface::{
    ScrollSurface, ScrollSurfaceState, TableScroll, table_band_body_rows, table_column_width,
};

#[cfg(test)]
#[path = "../../../test/runtime/render/scroll_surface.rs"]
mod scroll_surface_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/scroll_surface_table.rs"]
mod scroll_surface_table_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/bottom_box/support.rs"]
mod bottom_box_support;

#[cfg(test)]
#[path = "../../../test/runtime/render/bottom_box/stack.rs"]
mod bottom_box_stack_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/bottom_box/status.rs"]
mod bottom_box_status_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/bottom_box/input_box.rs"]
mod bottom_box_input_box_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/bottom_box/caret.rs"]
mod bottom_box_caret_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/stats.rs"]
mod stats_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/row_cache.rs"]
mod row_cache_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/empty_state.rs"]
mod empty_state_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/picker_footer.rs"]
mod picker_footer_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/picker_table.rs"]
mod picker_table_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/popup_hint_row.rs"]
mod popup_hint_row_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/popup_backdrop.rs"]
mod popup_backdrop_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/popup_content_inset.rs"]
mod popup_content_inset_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/scroll_panel_position.rs"]
mod scroll_panel_position_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/scroll_panel_scrollbar.rs"]
mod scroll_panel_scrollbar_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/chrome_margin.rs"]
mod chrome_margin_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/chrome_colour.rs"]
mod chrome_colour_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/frame.rs"]
pub(super) mod frame_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/selection_render.rs"]
pub(super) mod selection_render_test;

#[cfg(test)]
#[path = "../../../test/runtime/render/transcript.rs"]
mod transcript_test;

//! The session's frame views: the boot banner above the first prompt, and the
//! composer the user types into.

use agnt_render::transcript::ir::{ContentLine, Span, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::composer::ComposerModel;
use crate::tty_loop::paint::display_width;
use crate::view::TtyView;

use super::support::{
    BOTTOM_LEFT, BOTTOM_RIGHT, INSERT, RULE, SIDE, TOP_LEFT, TOP_RIGHT, center, composed_rows, fit,
    inset, truncate_width,
};

// region:    --- Types

/// The content rows the frame keeps: the box grows to six rows and then holds them
/// while the draft scrolls inside, as the TUI's input box does (`usage.md:959`).
const COMPOSER_ROWS: usize = 6;

// endregion: --- Types

// region:    --- Functions

/// The boot banner: the logo's own rows, each centered on the paint width, and
/// the blank row the block closes on.
///
/// One block, painted once before the first prompt line and never again: the
/// banner is the session's opening frame, not part of the live block the host
/// repaints on every message. The blank row is the banner's own: it is what keeps
/// the first transcript row clear of the logo, and the plan owes no row for it.
///
/// Every row is fitted to the paint width, so the block is a rectangle: a row's
/// blank cells are the centering's own, which is what lets the two surfaces' banners
/// be compared cell for cell.
pub(crate) fn view_banner(text: &str, columns: u16, paint: &LoopPaint) -> String {
    let width = usize::from(columns);
    let mut rows: Vec<ContentLine> = text
        .lines()
        .map(|row| ContentLine::single(fit(&center(row, width), width), StyleHint::Banner))
        .collect();
    rows.push(ContentLine::single(fit("", width), StyleHint::Banner));
    rows.into_iter()
        .map(|line| line.styled_line(paint.use_color, &paint.theme))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The boot banner as the pane draws it: the logo's rows centered in the columns the pane
/// gives its content, every one of them led by the pane's own side margin.
///
/// The block is the TUI's opening chrome, which is planned and painted inside the same
/// inset, so the first transcript row stands clear of the logo on both surfaces.
pub(crate) fn view_boot_banner(text: &str, columns: u16, paint: &LoopPaint) -> String {
    let banner = view_banner(
        text,
        crate::transcript_view::content_columns(columns),
        paint,
    );
    inset(&banner, columns)
}

/// The framed block: the rounded rules over `columns` cells with `contents` between
/// them, one framed row per content row, every rule and side in `ink`.
///
/// The frame spends one column on each side, so every row it returns is exactly
/// `columns` cells and never more: that is what lets the paint's arithmetic stay
/// exact, because a frame row cannot wrap. A content row narrower than the space
/// between the sides is filled to it, so the frame's columns line up whatever the
/// content says — the block reads as one box.
///
/// The ink is the caller's, because which block takes the keys is the composition's
/// fact: the composer's frame is the surface the input is answered in, and every
/// other block that stands in its place is chrome around a block that is not.
pub(crate) fn view_frame(
    contents: Vec<ContentLine>,
    columns: usize,
    ink: StyleHint,
    paint: &LoopPaint,
) -> String {
    let inner = columns.saturating_sub(2);
    let rule = std::iter::repeat_n(RULE, inner).collect::<String>();
    let mut rows = Vec::with_capacity(contents.len() + 2);
    rows.push(ContentLine::single(
        format!("{TOP_LEFT}{rule}{TOP_RIGHT}"),
        ink.clone(),
    ));
    rows.extend(
        contents
            .into_iter()
            .map(|content| framed_row(content, inner, &ink)),
    );
    rows.push(ContentLine::single(
        format!("{BOTTOM_LEFT}{rule}{BOTTOM_RIGHT}"),
        ink,
    ));
    rows.into_iter()
        .map(|line| line.styled_line(paint.use_color, &paint.theme))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The composer, framed: the rounded border over the paint width, the mode
/// indicator column, the draft with its caret, wrapped by display width inside
/// the frame.
///
/// The border wears the focus ink: the input is the block this surface answers in —
/// this mode has one pane and the loop owns it — so the frame is the focused one the
/// pane paints around its own input box.
///
/// The content rows are at most [`COMPOSER_ROWS`] and the window ends on the caret's
/// own row, so a draft longer than the box scrolls inside it instead of pushing the
/// status line and the transcript up: the caret stays visible, and the window moves
/// only as far as the caret's row requires. The window is derived here from the
/// draft, the caret, and the rows the wrap produced — the model keeps no second copy
/// of it that could disagree.
pub(crate) fn view_composer_frame(
    model: &ComposerModel,
    columns: u16,
    paint: &LoopPaint,
) -> String {
    let columns = usize::from(columns);
    let inner = columns.saturating_sub(2);
    let (marker, gutter, text_width) = if inner >= 2 {
        (INSERT, "  ", inner - 2)
    } else {
        ("", "", inner)
    };

    let (wrapped, caret) = composed_rows(model, text_width);
    let contents = wrapped
        .iter()
        .skip(window_start(caret))
        .take(COMPOSER_ROWS)
        .enumerate()
        .map(|(index, row)| {
            let column = if index == 0 { marker } else { gutter };
            ContentLine::from_spans(vec![
                Span::new(column.to_string(), StyleHint::RoleUser),
                Span::normal(fit(row, text_width)),
            ])
        })
        .collect();
    view_frame(contents, columns, StyleHint::Focus, paint)
}

// endregion: --- Functions

// region:    --- Support

/// One framed row: the side, the content clipped and filled to the frame's inside, the side.
///
/// The clip is the frame's own: a content row wider than the space between the sides is cut
/// there, so the row a wide draft or a wide card draws stays inside its box — a row the
/// terminal wraps breaks the box's sides, and the frame spends one column on each. The cut
/// falls span by span, so the ink a row's visible cells wear is the ink the view gave them.
///
/// The measure is display columns, so a wide glyph is cut at its own width and never at a
/// character count. The fill is cells, not words: a side-to-side box needs every row of its
/// inside painted, so the row carries the spaces up to the second side.
fn framed_row(content: ContentLine, inner: usize, ink: &StyleHint) -> ContentLine {
    let mut spans = Vec::with_capacity(content.spans.len() + 3);
    spans.push(Span::new(SIDE.to_string(), ink.clone()));
    let mut cells = 0usize;
    for span in content.spans {
        let room = inner.saturating_sub(cells);
        if room == 0 {
            break;
        }
        let fits = display_width(&span.text) <= room;
        let text = if fits {
            span.text
        } else {
            truncate_width(&span.text, room)
        };
        cells += display_width(&text);
        spans.push(Span::new(text, span.hint));
        if !fits {
            break;
        }
    }
    if cells < inner {
        spans.push(Span::normal(" ".repeat(inner - cells)));
    }
    spans.push(Span::new(SIDE.to_string(), ink.clone()));
    ContentLine::from_spans(spans)
}

/// Where the drawn window starts: as high as the caret's own row needs, so the
/// caret is the last visible row while the draft has rows above it to show it with,
/// and the first row whenever the draft is no taller than the box.
fn window_start(caret: usize) -> usize {
    caret.saturating_sub(COMPOSER_ROWS - 1)
}

// endregion: --- Support

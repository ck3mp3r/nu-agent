// region:    --- Modules

#[path = "yank/gutter.rs"]
mod gutter;

// endregion: --- Modules

use super::*;
use crate::state::InputMode;
use crate::state::selection::{CellAnchor, CellSelection, TranscriptSelection};
use agnt_render::transcript::entry::{MessageEntry, NoticeEntry, TranscriptEntry};
use agnt_render::transcript::ir::{MessageRole, NoticeKind};

/// The yank payload for a selection equals the rows the renderer displays for
/// the same range — lane prefixes, separator blanks, and wrapped rows included.
#[test]
fn yank_payload_matches_displayed_rows() -> Result<()> {
    // -- Setup & Fixtures: a user prompt that wraps plus an assistant reply.
    let mut coord = RuntimeCoordinator::new(40, 20, None);
    coord.state.transcript.push_entry(user_entry(
        "a user prompt long enough to wrap at the narrow pane width",
    ));
    coord
        .state
        .transcript
        .push_entry(assistant_entry("assistant reply"));
    let columns = 40u16;
    let list_width = columns - 2;
    coord.state.transcript.rebuild_memo(list_width as usize);
    let total = coord.state.transcript.total_visual_rows();
    assert!(total > 1, "fixture must span several visual rows");

    // -- Exec: render the pane with a viewport exactly as tall as the content,
    // so no bottom-align padding rows are added.
    let terminal = render_transcript_pane_to_backend(&mut coord, columns, total as u16, true, 0);
    let displayed: Vec<String> = (0..total as u16)
        .map(|y| {
            let mut row = String::new();
            for x in 0..list_width {
                if let Some(cell) = terminal.backend().buffer().cell((x, y)) {
                    row.push(cell.symbol().chars().next().unwrap_or(' '));
                }
            }
            row.trim_end().to_string()
        })
        .collect();

    // -- Exec: yank the whole transcript.
    coord.state.scroll.transcript_area = Rect::new(0, 0, columns, total as u16);
    let mut sel = TranscriptSelection::new(0);
    sel.set_cursor(total - 1);
    coord.state.scroll.selection = Some(sel);
    let payload = coord
        .state
        .yank_selection_payload()
        .ok_or("should have a yank payload")?;

    // -- Check
    assert_eq!(payload, displayed.join("\n"));
    Ok(())
}

/// WHEN the transcript yanks a stamped prompt, THE copied text SHALL carry the
/// footer line: the footer is a painted row like any other, and the yank reads
/// the rows the pane paints.
#[test]
fn yank_payload_carries_the_prompt_footer() -> Result<()> {
    // -- Setup & Fixtures: a stamped user prompt, one prose row plus its footer.
    let mut coord = RuntimeCoordinator::new(40, 20, None);
    coord
        .state
        .transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::User,
            markdown: "a user prompt".to_string(),
            timestamp_millis: Some(1_765_000_000_000),
            model: Some("openai/gpt-5".to_string()),
            agent: None,
        }));
    let columns = 40u16;
    let list_width = columns - 2;
    coord.state.transcript.rebuild_memo(list_width as usize);
    let total = coord.state.transcript.total_visual_rows();
    assert!(
        total >= 2,
        "the fixture must measure the prose row plus the footer, got {total}"
    );

    // -- Exec: render a viewport exactly as tall as the content, then yank it.
    let terminal = render_transcript_pane_to_backend(&mut coord, columns, total as u16, true, 0);
    let displayed: Vec<String> = (0..total as u16)
        .map(|y| {
            let mut row = String::new();
            for x in 0..list_width {
                if let Some(cell) = terminal.backend().buffer().cell((x, y)) {
                    row.push(cell.symbol().chars().next().unwrap_or(' '));
                }
            }
            row.trim_end().to_string()
        })
        .collect();
    coord.state.scroll.transcript_area = Rect::new(0, 0, columns, total as u16);
    let mut sel = TranscriptSelection::new(0);
    sel.set_cursor(total - 1);
    coord.state.scroll.selection = Some(sel);
    let payload = coord
        .state
        .yank_selection_payload()
        .ok_or("should have a yank payload")?;

    // -- Check: the payload is the painted rows, footer included.
    assert_eq!(payload, displayed.join("\n"));
    assert_eq!(
        payload.lines().count(),
        displayed.len(),
        "every painted row is copied"
    );
    assert!(
        payload.contains("openai/gpt-5"),
        "the copied text carries the footer's model segment: {payload:?}"
    );
    // -- Check: the margin between the body and the footer copies too — the pane
    // and the payload render the same rows, so a displayed margin row is a copied
    // margin row (no display/copy drift). The rail column is constant, so the
    // copied margin is the lane's rail and nothing else.
    let footer_index = payload
        .lines()
        .position(|line| line.contains("openai/gpt-5"))
        .ok_or("the payload must hold the footer line")?;
    assert!(
        footer_index > 0
            && payload
                .lines()
                .nth(footer_index - 1)
                .is_some_and(|line| line == "╎"),
        "the margin row copies as the rail alone, directly above the footer: {payload:?}"
    );
    Ok(())
}

/// The highlight and the yank identify the same rows when the pane bottom-aligns
/// a short transcript: the content's first row paints at the centering pad, so
/// the highlight must ride the pad too — never the blank rows above the content.
#[test]
fn short_transcript_highlight_and_yank_share_the_painted_rows() -> Result<()> {
    // -- Setup & Fixtures: a transcript shorter than the viewport, so the pane
    // centers it with padding rows above and below.
    let mut coord = RuntimeCoordinator::new(40, 24, None);
    coord.state.transcript.push_entry(user_entry(
        "a user prompt long enough to wrap at the narrow pane width",
    ));
    coord
        .state
        .transcript
        .push_entry(assistant_entry("assistant reply"));
    let columns = 40u16;
    let rows = 24u16;
    let list_width = columns - 2;
    coord.state.transcript.rebuild_memo(list_width as usize);
    let total = coord.state.transcript.total_visual_rows();
    assert!(
        total < rows as usize,
        "fixture must be shorter than the viewport so the pane pads it"
    );
    let top_pad = (rows as usize - total) / 2;

    // The selection covers exactly the content's visual rows.
    let mut sel = TranscriptSelection::new(0);
    sel.set_cursor(total - 1);
    coord.state.scroll.selection = Some(sel);
    coord.state.input.mode = InputMode::Visual;
    coord.state.scroll.transcript_area = Rect::new(0, 0, columns, rows);

    // -- Exec: render the pane without tail-following, so the window starts at
    // absolute row 0 and the centering pad puts it at screen row `top_pad`.
    let terminal = render_transcript_pane_to_backend(&mut coord, columns, rows, false, 0);
    let displayed: Vec<String> = (0..total)
        .map(|row| {
            let y = (top_pad + row) as u16;
            let mut text = String::new();
            for x in 0..list_width {
                if let Some(cell) = terminal.backend().buffer().cell((x, y)) {
                    text.push(cell.symbol().chars().next().unwrap_or(' '));
                }
            }
            text.trim_end().to_string()
        })
        .collect();

    // -- Exec: yank the same selection.
    let payload = coord
        .state
        .yank_selection_payload()
        .ok_or("should have a yank payload")?;

    // -- Check: the copied bytes are the painted rows of the selection.
    assert_eq!(payload, displayed.join("\n"));

    // -- Check: the highlight covers the content rows' painted positions and
    // never the centering padding.
    let highlight = coord.theme.selection_bg.bg;
    for y in 0..rows as usize {
        let selected_row = (top_pad..top_pad + total).contains(&y);
        for x in 0..list_width {
            let bg = cell_bg(&terminal, x, y as u16);
            if selected_row {
                assert_eq!(bg, highlight, "content screen row {y} col {x} is selected");
            } else {
                assert_ne!(
                    bg, highlight,
                    "padding screen row {y} col {x} is not selected"
                );
            }
        }
    }
    Ok(())
}

// region:    --- Mouse copy payload

/// The pane columns and rows the mouse-copy fixtures paint into.
const COPY_COLUMNS: u16 = 40;
const COPY_ROWS: u16 = 20;

/// A mouse selection from `(anchor_row, 0)` to `(cursor_row, last_column)` over the
/// whole width of its rows.
fn whole_rows(anchor_row: usize, cursor_row: usize, last_column: usize) -> CellSelection {
    CellSelection {
        anchor: CellAnchor {
            entry_id: 0,
            plan_row: anchor_row,
            column: 0,
        },
        cursor: CellAnchor {
            entry_id: 0,
            plan_row: cursor_row,
            column: last_column,
        },
    }
}

/// The rows the pane paints, trimmed, one per plan row.
fn displayed_rows(coord: &mut RuntimeCoordinator, total: usize) -> Result<Vec<String>> {
    let terminal = render_transcript_pane_to_backend(coord, COPY_COLUMNS, total as u16, true, 0);
    let list_width = usize::from(COPY_COLUMNS - 2);
    Ok((0..total as u16)
        .map(|y| {
            let mut row = String::new();
            for x in 0..list_width {
                if let Some(cell) = terminal.backend().buffer().cell((x as u16, y)) {
                    row.push(cell.symbol().chars().next().unwrap_or(' '));
                }
            }
            row.trim_end().to_string()
        })
        .collect())
}

/// WHEN the selection spans the soft-wrapped continuation rows of one displayed row,
/// THEN they join with no newline; a newline separates the rows a source line opens
/// (Q9).
#[test]
fn mouse_copy_joins_wrapped_rows_and_splits_distinct_ones() -> Result<()> {
    // -- Setup & Fixtures: a user prompt that wraps at the narrow pane, then a
    // two-line notice.
    let mut coord = RuntimeCoordinator::new(COPY_COLUMNS, COPY_ROWS, None);
    coord.state.transcript.push_entry(user_entry(
        "a user prompt long enough to wrap at the narrow pane width",
    ));
    coord
        .state
        .transcript
        .push_entry(TranscriptEntry::Notice(NoticeEntry {
            kind: NoticeKind::System,
            text: "first note\nsecond note".to_string(),
        }));
    let list_width = usize::from(COPY_COLUMNS - 2);
    coord.state.transcript.rebuild_memo(list_width);
    coord.state.scroll.transcript_area = Rect::new(0, 0, COPY_COLUMNS, COPY_ROWS);
    let total = coord.state.transcript.total_visual_rows();
    let wrapped = coord.state.transcript.wrapped_rows(0, total - 1);
    let wrap_row = wrapped
        .iter()
        .position(|&it| it)
        .ok_or("the fixture prompt must wrap")?;
    let wrapped_pair = (wrap_row - 1, wrap_row);
    let notice_row = coord
        .state
        .transcript
        .frame_plan()
        .items
        .iter()
        .filter(|item| item.rows.is_empty())
        .find(|item| item.index == 1)
        .map(|item| item.rect.row)
        .ok_or("the notice has a planned row")?;
    let displayed = displayed_rows(&mut coord, total)?;
    let first = content_only(&coord, &displayed, wrapped_pair.0)?;
    let second = content_only(&coord, &displayed, wrapped_pair.1)?;

    // -- Exec: a selection across the wrapped pair only.
    coord.state.scroll.cell_selection =
        Some(whole_rows(wrapped_pair.0, wrapped_pair.1, list_width - 1));
    let joined = coord
        .state
        .cell_selection_text()
        .ok_or("the wrapped rows carry text")?;

    // -- Check: the two rows of one displayed row join with no newline.
    assert_eq!(
        joined,
        format!("{first}{second}"),
        "a wrapped continuation joins its own row without a newline"
    );
    assert!(
        !joined.contains('\n'),
        "one displayed row copies as one line"
    );

    // -- Exec: a selection across both lines of the notice.
    coord.state.scroll.cell_selection =
        Some(whole_rows(notice_row, notice_row + 1, list_width - 1));
    let split = coord
        .state
        .cell_selection_text()
        .ok_or("the notice rows carry text")?;

    // -- Check: two displayed rows are separated by a newline, and the first keeps
    // its line whole.
    let first = content_only(&coord, &displayed, notice_row)?;
    let second = content_only(&coord, &displayed, notice_row + 1)?;
    assert_eq!(
        split,
        format!("{first}\n{second}"),
        "a newline separates two displayed rows"
    );
    Ok(())
}

/// The displayed row `row` as the mouse copy reads it: its content columns only,
/// with the lane head dropped.
fn content_only(coord: &RuntimeCoordinator, displayed: &[String], row: usize) -> Result<String> {
    let head = coord
        .state
        .transcript
        .row_head_columns(row)
        .ok_or("the row has head columns")?;
    let text = displayed.get(row).ok_or("the row is displayed")?;
    Ok(text.chars().skip(head).collect())
}

/// WHEN the selection covers a row's head and runs past its text, THEN the payload
/// drops the gutter, keeps the content from its first column, and holds no
/// trailing blank padding (Q9).
#[test]
fn mouse_copy_excludes_the_gutter_and_trims_the_trailing_padding() -> Result<()> {
    // -- Setup & Fixtures: one short assistant line, whose painted row is padded to
    // the pane's width.
    let mut coord = RuntimeCoordinator::new(COPY_COLUMNS, COPY_ROWS, None);
    coord
        .state
        .transcript
        .push_entry(assistant_entry("alpha beta"));
    let list_width = usize::from(COPY_COLUMNS - 2);
    coord.state.transcript.rebuild_memo(list_width);
    coord.state.scroll.transcript_area = Rect::new(0, 0, COPY_COLUMNS, COPY_ROWS);
    let total = coord.state.transcript.total_visual_rows();
    let displayed = displayed_rows(&mut coord, total)?;
    let content_row = coord
        .state
        .transcript
        .frame_plan()
        .items
        .iter()
        .filter(|item| item.rows.is_empty())
        .find(|item| item.index == 0)
        .map(|item| item.rect.row)
        .ok_or("the entry has a planned row")?;

    // -- Exec: the whole painted width of that row, head and padding included.
    coord.state.scroll.cell_selection = Some(whole_rows(content_row, content_row, list_width - 1));
    let payload = coord
        .state
        .cell_selection_text()
        .ok_or("the row carries text")?;

    // -- Check: the painted row's content, its lane head dropped and its blank
    // padding gone.
    assert_eq!(payload, content_only(&coord, &displayed, content_row)?);
    assert!(
        payload.ends_with("alpha beta"),
        "the trailing padding is dropped: {payload:?}"
    );
    assert!(
        !payload.ends_with(' ') && !payload.starts_with(' '),
        "the lane's blank head columns are dropped: {payload:?}"
    );

    // -- Exec: a range that opens inside the content and runs to the row's edge.
    coord.state.scroll.cell_selection = Some(CellSelection {
        anchor: CellAnchor {
            entry_id: 0,
            plan_row: content_row,
            column: 3,
        },
        cursor: CellAnchor {
            entry_id: 0,
            plan_row: content_row,
            column: list_width - 1,
        },
    });
    let shifted = coord
        .state
        .cell_selection_text()
        .ok_or("the row carries text")?;

    // -- Check: the range's own first cell is kept, the tail still gone.
    assert_eq!(
        shifted,
        displayed[content_row].chars().skip(3).collect::<String>(),
        "the range's own leading cells stay as painted"
    );
    Ok(())
}

// endregion: --- Mouse copy payload

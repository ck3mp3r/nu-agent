//! The row-cell geometry: the word set (Q19), the blank run a double click takes
//! (Q22), the wide grapheme's anchor column (Q1), and the clip at the row's right
//! edge that the encoder applies.

use super::*;

use agnt_render::LaneKind;
use agnt_render::LaneLine;
use agnt_render::Theme;
use agnt_render::transcript::ir::{ContentLine, StyleHint};
use agnt_render::transcript::render::RowIR;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::widgets::{PaintCtx, encode_row};

// region:    --- Test Support

/// A painted row of one lane: the lane's own head under a closed rail, and
/// `content` as its body.
fn painted(lane: LaneKind, content: &str) -> RowIR {
    RowIR {
        lane: Some(lane),
        head: LaneLine::new(lane).head(None, false),
        line: ContentLine::single(content.to_string(), StyleHint::Normal),
        wrapped: false,
    }
}

/// The cells of one painted row at `width`.
fn cells(lane: LaneKind, content: &str, width: usize) -> RowCells {
    RowCells::from_row(&painted(lane, content), width)
}

/// The first column the pane's own encoder paints `glyph` at: the encoder is the
/// reference the row cells answer to.
fn painted_column(row: &RowIR, width: usize, glyph: &str) -> Result<usize> {
    let mut buffer = Buffer::empty(Rect::new(0, 0, u16::try_from(width)?, 1));
    encode_row(
        &mut buffer,
        0,
        width,
        row,
        PaintCtx {
            theme: &Theme::default(),
            now_millis: 0,
        },
    );
    (0..width)
        .find(|&column| {
            u16::try_from(column)
                .ok()
                .and_then(|x| buffer.cell((x, 0)))
                .is_some_and(|cell| cell.symbol() == glyph)
        })
        .ok_or_else(|| format!("the encoder should paint `{glyph}`").into())
}

// endregion: --- Test Support

#[test]
fn test_row_cells_word_run_covers_the_kitty_word_set() -> Result<()> {
    // -- Setup & Fixtures: every character of the kitty word set — the
    // alphanumerics and the thirteen symbols — between two letters.
    let members = [
        'a', 'Z', '7', '_', '-', '.', '/', '@', ':', '~', '?', '&', '=', '%', '+', '#',
    ];

    // -- Exec & Check: each symbol keeps the word one run.
    for member in members {
        let row = cells(LaneKind::Assistant, &format!("a{member}a"), 40);
        assert_eq!(
            row.word_range(3),
            Some((2, 5)),
            "`{member}` belongs to the word run"
        );
    }

    // -- Setup & Fixtures: a character outside the set between two letters.
    let row = cells(LaneKind::Assistant, "a(a", 40);

    // -- Exec & Check: the run stops at the paren, which owns no word character.
    assert_eq!(
        row.word_range(2),
        Some((2, 3)),
        "the run stops at the paren"
    );
    assert_eq!(
        row.word_range(3),
        None,
        "the paren carries no word character"
    );
    assert_eq!(row.word_range(4), Some((4, 5)), "the run after the paren");
    Ok(())
}

#[test]
fn test_row_cells_blank_run_covers_the_gutter_and_whitespace() -> Result<()> {
    // -- Setup & Fixtures: an assistant row with a two-column head and a content
    // that opens on a space.
    let row = cells(LaneKind::Assistant, " ab  cd", 20);

    // -- Exec & Check: the head's columns and the content's own space are one run.
    assert_eq!(
        row.blank_range(0),
        Some((0, 3)),
        "the head and the space beside it"
    );
    assert_eq!(
        row.blank_range(2),
        Some((0, 3)),
        "any column of the run answers it"
    );
    assert_eq!(row.blank_range(5), Some((5, 7)), "the pair of spaces");
    assert_eq!(row.blank_range(3), None, "a letter is no blank cell");
    assert_eq!(
        row.blank_range(9),
        Some((9, 20)),
        "the blank tail runs to the edge"
    );

    // -- Setup & Fixtures: a row whose head carries the lane's marker glyph.
    let row = cells(LaneKind::User, "ok", 12);

    // -- Exec & Check: the marker glyph sits in the head, so it is blank too (Q22).
    assert_eq!(
        row.blank_range(0),
        Some((0, 2)),
        "the user rail is one blank run"
    );
    assert_eq!(
        row.double_click_range(1),
        (0, 2),
        "a double click on the rail takes it"
    );
    Ok(())
}

#[test]
fn test_row_cells_double_click_range_covers_a_word_or_one_cell() -> Result<()> {
    // -- Setup & Fixtures: two words separated by one space.
    let row = cells(LaneKind::Assistant, "word tail", 20);

    // -- Exec & Check: a word cell takes its run, a blank cell the whitespace.
    assert_eq!(row.double_click_range(2), (2, 6), "the first word");
    assert_eq!(
        row.double_click_range(6),
        (6, 7),
        "the space between the words"
    );
    assert_eq!(row.double_click_range(9), (7, 11), "the second word");
    Ok(())
}

#[test]
fn test_row_cells_wide_grapheme_columns_name_the_anchor_column() -> Result<()> {
    // -- Setup & Fixtures: a row with a double-width ideograph after one letter.
    let row = cells(LaneKind::Assistant, "a界b", 20);

    // -- Exec & Check: the glyph's first column is its anchor and the column it
    // covers names that anchor.
    assert_eq!(row.anchor_column(3), 3, "the glyph's own column");
    assert_eq!(
        row.anchor_column(4),
        3,
        "the covered column names the anchor"
    );
    assert_eq!(row.anchor_column(5), 5, "the letter after the glyph");
    assert_eq!(
        row.word_range(4),
        Some((2, 6)),
        "a covered cell is part of its word run"
    );
    Ok(())
}

#[test]
fn test_row_cells_presentation_sequences_lay_out_as_painted() -> Result<()> {
    // -- Setup & Fixtures: a row per presentation sequence, each between two
    // letters after the lane's two-column head: the emoji presentation `❤️`
    // (U+2764 + VS16, two cells), the text presentation `♈︎` (U+2648 + VS15, one
    // cell), and the halfwidth voiced katakana `ｶﾞ` (U+FF76 + U+FF9E), whose width
    // the encoder computes with its own terminal rule.
    let emoji = cells(LaneKind::Assistant, "a\u{2764}\u{FE0F}b", 20);
    let text = cells(LaneKind::Assistant, "a\u{2648}\u{FE0E}b", 20);
    let kana_row = painted(LaneKind::Assistant, "a\u{FF76}\u{FF9E}b");
    let katakana = RowCells::from_row(&kana_row, 20);

    // -- Exec & Check: the emoji presentation takes two columns, so the letter after
    // it stays one column off the anchor and the covered column names the anchor.
    assert_eq!(emoji.anchor_column(3), 3, "the sequence's own column");
    assert_eq!(
        emoji.anchor_column(4),
        3,
        "the emoji sequence covers its second column"
    );
    assert_eq!(emoji.anchor_column(5), 5, "the letter after the sequence");

    // -- Exec & Check: the text presentation takes one column, so the letter after it
    // sits one column earlier.
    assert_eq!(text.anchor_column(3), 3, "the sequence's own column");
    assert_eq!(
        text.anchor_column(4),
        4,
        "the letter follows the one-cell glyph"
    );

    // -- Exec & Check: the kana covers the column beside its anchor, and the letter
    // after it names its own column where the encoder painted it.
    let letter = painted_column(&kana_row, 20, "b")?;
    assert!(letter > 4, "the kana's cluster spans more than one column");
    assert_eq!(
        katakana.anchor_column(4),
        3,
        "the cluster's covered column names its anchor"
    );
    assert_eq!(
        katakana.anchor_column(letter),
        letter,
        "the letter after the kana is its own cell"
    );
    Ok(())
}

#[test]
fn test_row_cells_clip_at_the_row_width() -> Result<()> {
    // -- Setup & Fixtures: a five-column row whose head takes two of them.
    let row = cells(LaneKind::Assistant, "abcdef", 5);

    // -- Exec & Check: only the columns the encoder paints are cells of the row.
    assert_eq!(row.row_range(), (0, 5));
    assert_eq!(row.anchor_column(4), 4, "the last painted column");
    assert_eq!(
        row.anchor_column(9),
        4,
        "a column past the edge clamps to the last cell"
    );

    // -- Setup & Fixtures: a wide grapheme that would straddle the right edge.
    let row = cells(LaneKind::Assistant, "a界", 4);

    // -- Exec & Check: the glyph is dropped, so its would-be first column is blank.
    assert_eq!(row.anchor_column(3), 3);
    assert_eq!(
        row.blank_range(3),
        Some((3, 4)),
        "the dropped glyph leaves a blank cell"
    );
    Ok(())
}

#[test]
fn test_row_cells_blank_row_paints_no_word() -> Result<()> {
    // -- Setup & Fixtures: a spacer row's cells at the pane's row width.
    let row = RowCells::blank(6);

    // -- Exec & Check: every column is blank and no column is a word cell.
    assert_eq!(row.row_range(), (0, 6));
    assert_eq!(row.word_range(0), None);
    assert_eq!(row.blank_range(0), Some((0, 6)));
    Ok(())
}

#[test]
fn test_cell_unit_of_presses_maps_press_counts() {
    // -- Setup & Fixtures: no press, one press, two, three, and more (Q1).
    let cases = [
        (0u8, CellUnit::Cell),
        (1, CellUnit::Cell),
        (2, CellUnit::Word),
        (3, CellUnit::Row),
        (4, CellUnit::Row),
    ];

    // -- Exec & Check
    for (presses, expected) in cases {
        assert_eq!(CellUnit::of_presses(presses), expected, "{presses} presses");
    }
}

#[test]
fn test_cell_selection_over_spans_the_unit_range_and_extends() -> Result<()> {
    // -- Setup & Fixtures: a hit on the first word of an assistant row.
    let hit = CellHit::new(0, 7, 3, 2, cells(LaneKind::Assistant, "word tail", 20));
    let (start, end) = hit.unit_range(CellUnit::Word);

    // -- Exec
    let mut selection = CellSelection::over(&hit, start, end);

    // -- Check: the anchor is the run's first cell and the cursor its last.
    assert_eq!(
        selection.anchor,
        CellAnchor {
            entry_id: 7,
            plan_row: 3,
            column: 2,
        }
    );
    assert_eq!(selection.cursor.column, 5);

    // -- Exec: the cursor moves to another cell of the row.
    let reached = hit.anchor_at(8);
    selection.set_cursor(reached);

    // -- Check: the anchor stays and the cursor follows.
    assert_eq!(selection.anchor.column, 2);
    assert_eq!(selection.cursor.column, 8);
    Ok(())
}

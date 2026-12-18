//! The paint's arithmetic: the physical rows a block takes, the pane row the live
//! region stands on, and the bytes that erase it.

use crate::tty_loop::paint::{
    CLEAR_VIEWPORT, block_bytes, block_rows, display_width, erase_to, origin_below, origin_live,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// `count` copies of `ch`, for the widths a case needs.
fn repeated(ch: char, count: usize) -> String {
    std::iter::repeat_n(ch, count).collect()
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN a block is measured, THEN the count is the physical count: a row past the
/// terminal's width is several rows, and a glyph is the cells it draws.
#[test]
fn test_paint_counts_the_physical_rows_a_block_occupies() -> Result<()> {
    // -- Setup & Fixtures
    let wide = "a".repeat(400);
    let query_line = format!("Query: {}", repeated('a', 40));
    let cases: [(&str, &str, u16, usize); 9] = [
        ("an empty block", "", 80, 1),
        ("one short row", "one row", 80, 1),
        ("three rows", "one\ntwo\nthree", 80, 3),
        ("a row of exactly the width", "abcd", 4, 1),
        ("a row of twice the width", "abcdefgh", 4, 2),
        ("a row one cell past a multiple", "abcdefghi", 4, 3),
        ("a 40-character query line", &query_line, 20, 3),
        ("wide glyphs", "\u{250c}\u{2500}\u{2500}\u{2510}", 2, 2),
        ("a row wider than the terminal", &wide, 80, 5),
    ];

    // -- Exec & Check
    for (case, block, columns, expected) in cases {
        assert_eq!(
            block_rows(block, columns),
            expected,
            "{case}: the row count is the physical count"
        );
    }
    Ok(())
}

/// WHEN the query a picker was opened with grows past the paint width, THEN the row it paints
/// is wider than the terminal and the rows it takes exceed its logical rows: the short count
/// a relative climb would come from.
#[test]
fn test_paint_the_grown_query_line_needs_more_rows_than_it_has_lines() -> Result<()> {
    // -- Setup & Fixtures
    let query_line = format!("Query: {}", repeated('a', 40));

    // -- Exec & Check
    assert_eq!(
        display_width(&query_line),
        47,
        "the query line is 47 cells at any query length"
    );
    assert_eq!(query_line.lines().count(), 1, "one logical row");
    assert_eq!(
        block_rows(&query_line, 20),
        3,
        "three physical rows on a 20-column pane"
    );
    Ok(())
}

/// WHEN rows are printed above the live region, THEN it moves down by what they
/// took, and the pane's own bottom caps it: a print past the last row scrolled the
/// pane, and no row below its last exists.
#[test]
fn test_paint_advances_the_origin_by_the_rows_a_block_took() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&str, usize, usize, usize, usize); 6] = [
        ("nothing printed", 1, 0, 40, 1),
        ("one row", 1, 1, 40, 2),
        ("a wrapped row", 1, 3, 40, 4),
        ("the pane's last row", 39, 1, 40, 40),
        ("a print that fills the pane", 1, 39, 40, 40),
        ("a print past the pane's bottom", 38, 5, 40, 40),
    ];

    // -- Exec & Check
    for (case, origin, written, pane, expected) in cases {
        assert_eq!(
            origin_below(origin, written, pane),
            expected,
            "{case}: the region below starts on the row the print left it on"
        );
    }
    Ok(())
}

/// WHEN the live block is written, THEN its origin is unchanged while the block
/// fits, and lifted by the scroll when its last row passes the pane's bottom.
#[test]
fn test_paint_keeps_the_live_origin_until_the_block_passes_the_pane_bottom() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&str, usize, usize, usize, usize); 5] = [
        ("a block at the top", 1, 2, 40, 1),
        ("a block well above the bottom", 5, 4, 40, 5),
        ("a block whose last row is the pane's last", 38, 3, 40, 38),
        ("a block one row past the bottom", 38, 4, 40, 37),
        ("a block taller than the pane", 35, 10, 40, 31),
    ];

    // -- Exec & Check
    for (case, origin, rows, pane, expected) in cases {
        assert_eq!(
            origin_live(origin, rows, pane),
            expected,
            "{case}: the origin is where the block's first row stands after the scroll"
        );
    }
    assert_eq!(
        origin_live(1, 50, 40),
        1,
        "a block far taller than the pane stands on its first row"
    );
    Ok(())
}

/// WHEN the erase is built, THEN it is one absolute jump to the origin and a clear
/// down: no count, and no cursor-up anywhere.
#[test]
fn test_paint_erases_with_an_absolute_jump_and_a_clear_down() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [(1, "\x1b[1;1H\x1b[J"), (7, "\x1b[7;1H\x1b[J")];

    // -- Exec & Check
    for (origin, expected) in cases {
        assert_eq!(
            erase_to(origin),
            expected,
            "the erase addresses row {origin}"
        );
    }
    assert_eq!(
        CLEAR_VIEWPORT, "\x1b[H\x1b[2J",
        "a resize clears the viewport rather than climbing out of it"
    );
    Ok(())
}

/// WHEN a block is written, THEN every row is returned to column one, and the last
/// row carries no newline: the cursor ends on the row the origin is measured from.
#[test]
fn test_paint_returns_every_row_to_column_one() -> Result<()> {
    // -- Exec & Check
    assert_eq!(block_bytes("a\nb"), "\ra\n\rb");
    assert_eq!(block_bytes(""), "\r");
    assert_eq!(
        block_bytes("one\n"),
        "\rone\n\r",
        "a trailing row is still a row the terminal holds"
    );
    Ok(())
}

// endregion: --- Drivers

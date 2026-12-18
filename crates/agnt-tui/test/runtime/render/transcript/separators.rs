use super::*;

// ---------------------------------------------------------------------------
// The frame's close after a user block
// ---------------------------------------------------------------------------

#[test]
fn render_loop_final_user_block_closes_on_its_own_margin_row() -> Result<()> {
    // -- Setup & Fixtures: one user entry, and it is the final entry.
    let mut coord = RuntimeCoordinator::new(40, 3, None);
    let columns = 40u16;
    let rows = 3u16;
    coord.state.transcript.push_entry(user_entry("hi"));

    // -- Exec
    let terminal = render_transcript_pane_to_backend(&mut coord, columns, rows, true, 0);

    // -- Check: the block's own two margins and its prose = 3 visual rows, and the
    // frame adds no row after it.
    assert_eq!(
        coord.state.scroll.total_visual_rows, 3,
        "a final user block is its own three rows"
    );
    let full_bg = coord.theme.row_user_bg;
    for y in 0..3u16 {
        assert_eq!(
            cell_bg(&terminal, 1, y),
            Some(full_bg),
            "row {y} of the user block bleeds the user background"
        );
        assert_eq!(
            cell_symbol(&terminal, 0, y),
            "╎",
            "row {y} of the user block carries the user rail"
        );
    }
    Ok(())
}

#[test]
fn render_loop_no_trailing_separator_after_final_assistant_block() -> Result<()> {
    // -- Setup & Fixtures: one assistant entry as the final entry.
    let mut coord = RuntimeCoordinator::new(40, 1, None);
    coord.state.transcript.push_entry(assistant_entry("hi"));

    // -- Exec
    let terminal = render_transcript_pane_to_backend(&mut coord, 40, 1, true, 0);

    // -- Check: no trailing row — the total is the single content row.
    assert_eq!(
        coord.state.scroll.total_visual_rows, 1,
        "a non-user final block adds no trailing separator row"
    );
    let base = coord.theme.base;
    assert_eq!(
        cell_bg(&terminal, 1, 0),
        Some(base),
        "the assistant row stays on the base background"
    );
    Ok(())
}

#[test]
fn render_loop_user_followed_by_block_has_no_trailing_double_count() -> Result<()> {
    // -- Setup & Fixtures: a user block followed by an assistant block, so the
    // user block is NOT the final block. The user block carries its own margins;
    // the pair adds one bare row between them.
    let mut coord = RuntimeCoordinator::new(40, 20, None);
    coord.state.transcript.push_entry(user_entry("hi"));
    coord.state.transcript.push_entry(assistant_entry("hi"));

    // -- Exec
    render_transcript_pane_to_backend(&mut coord, 40, 20, true, 0);

    // -- Check: 3 (the user block's margins and prose) + 1 (the pair's bare row) +
    // 1 (assistant) = 5 rows; no second row follows the user block.
    assert_eq!(
        coord.state.scroll.total_visual_rows, 5,
        "the gap between user and assistant is one bare row, with no closing row of the block's in it"
    );
    Ok(())
}

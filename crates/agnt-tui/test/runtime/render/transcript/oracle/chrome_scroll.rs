//! The boot chrome inside the scroll domain: the banner and the blank row that
//! closes it are the scrollable surface's first rows, so they leave the viewport
//! as the transcript grows — exactly as a first item would, and exactly as the
//! TTY's banner leaves the terminal it was painted into.
//!
//! The four states are the regression's instrument: at scroll-top the banner opens
//! the viewport, under tail-follow it is gone, one row down its first row has left
//! while its last row and the plan's first row stand, and the block leaves at the
//! same content point on both surfaces.

use super::*;

use agnt_render::transcript::entry::STARTUP_LOGOS;
use agnt_render::transcript::render::RowContext;

/// The pane's columns: two wider than the rows' width, as the pane reserves its
/// two right-hand columns.
const PANE_COLUMNS: u16 = 60;
/// The pane's height: shorter than the grown transcript, so the pane scrolls.
const PANE_ROWS: u16 = 12;
/// The blocks the fixture grows the transcript with: each paints one row, and the
/// manager's bare gaps stand between them, so the plan is several times the pane.
const BLOCKS: usize = 10;

/// WHEN the transcript outgrows the pane, THEN the boot chrome SHALL be the
/// scrollable surface's first rows: at scroll-top the banner and its closing blank
/// open the viewport; under tail-follow they are gone; one row down the banner's
/// first row has left while its last row and the plan's first row stand; and the
/// block leaves the viewport at the content point the TTY's stream leaves it.
#[test]
fn test_oracle_boot_chrome_scrolls_off_as_the_transcript_grows() -> Result<()> {
    // -- Setup & Fixtures: the session's banner, then a transcript taller than the
    // pane it is drawn in.
    let mut coord = RuntimeCoordinator::new(PANE_COLUMNS, PANE_ROWS, None);
    coord.state.show_startup_logo();
    for index in 1..=BLOCKS {
        coord
            .state
            .transcript
            .push_entry(assistant_entry(&format!("assistant text {index}")));
    }
    let width = usize::from(PANE_COLUMNS - 2);
    coord.state.transcript.rebuild_memo(width);

    let logo = STARTUP_LOGOS.first().ok_or("the pool holds a logo")?;
    let logo_rows: Vec<&str> = logo.lines().collect();
    let chrome_rows = coord
        .state
        .boot_chrome
        .rows(&RowContext::new(width, false, 0))
        .len();
    let plan_rows = coord.state.transcript.total_visual_rows();
    let pane_rows = usize::from(PANE_ROWS);

    // -- Check: the fixture scrolls, and its chrome is the block the TTY paints
    // once before its first transcript row — the logo's own rows, then the blank
    // the block closes on. The pane centers that block on its content width and
    // the TTY centers it on the paint width, so the lines are compared as the
    // logo carries them, not as either surface shifts them.
    assert!(
        chrome_rows < pane_rows,
        "the chrome must fit the pane to be scrolled off it: {chrome_rows} of {pane_rows}"
    );
    assert!(
        chrome_rows + plan_rows > pane_rows,
        "the fixture must outgrow the pane: {chrome_rows} chrome + {plan_rows} plan rows"
    );
    assert_eq!(
        chrome_rows,
        logo_rows.len() + 1,
        "the chrome is the logo's rows and its closing blank: {logo:?}"
    );

    // -- Exec & Check: at scroll-top the banner opens the viewport and the plan's
    // first row stands directly under the block's closing blank.
    let top = painted_rows(&mut coord, false, 0)?;
    for (index, line) in logo_rows.iter().enumerate() {
        let painted = top
            .get(index)
            .ok_or_else(|| format!("the viewport paints the banner's row {index}: {top:?}"))?;
        assert_eq!(
            painted.trim(),
            line.trim(),
            "viewport row {index} is the banner's row {index}: {top:?}"
        );
    }
    assert!(
        top.get(chrome_rows - 1)
            .is_some_and(|row| row.trim().is_empty()),
        "the chrome closes on its blank row above the plan: {top:?}"
    );
    assert!(
        top.get(chrome_rows)
            .is_some_and(|row| row.contains("assistant text 1")),
        "the plan's first row stands one row under the chrome: {top:?}"
    );

    // -- Exec & Check: under tail-follow the banner is off the viewport, and the
    // transcript's last row is the last row the pane shows.
    let tail = painted_rows(&mut coord, true, 0)?;
    for line in &logo_rows {
        assert!(
            !tail.iter().any(|row| row.contains(line.trim())),
            "the banner is off the viewport under tail-follow: {line:?} in {tail:?}"
        );
    }
    assert!(
        tail.get(pane_rows - 1)
            .is_some_and(|row| row.contains(&format!("assistant text {BLOCKS}"))),
        "the transcript's last row is the pane's last row: {tail:?}"
    );

    // -- Exec & Check: one row down from the top, the banner's first row has left,
    // its last row still stands, and the plan's first row has entered under it.
    let one_down = painted_rows(&mut coord, false, 1)?;
    let banner_first = logo_rows.first().copied().unwrap_or_default();
    assert!(
        !one_down.iter().any(|row| row.contains(banner_first.trim())),
        "the banner's first row leaves first: {one_down:?}"
    );
    assert_eq!(
        one_down.first().map(|row| row.trim()),
        logo_rows.get(1).map(|line| line.trim()),
        "the banner's second row is the viewport's first: {one_down:?}"
    );
    assert!(
        one_down
            .get(chrome_rows - 2)
            .is_some_and(|row| row.trim().is_empty()),
        "the chrome's closing blank is still in view: {one_down:?}"
    );
    assert!(
        one_down
            .get(chrome_rows - 1)
            .is_some_and(|row| row.contains("assistant text 1")),
        "the plan's first row is in view under the chrome: {one_down:?}"
    );

    // -- Exec & Check: the banner leaves the viewport at the content point its own
    // block ends on — the row count the TTY's stream leaves it behind at, since
    // both surfaces paint the transcript's first row directly under the block.
    let past = painted_rows(&mut coord, false, chrome_rows)?;
    for line in &logo_rows {
        assert!(
            !past.iter().any(|row| row.contains(line.trim())),
            "the block's last row leaves at its own row count: {line:?} in {past:?}"
        );
    }
    assert!(
        past.first()
            .is_some_and(|row| row.contains("assistant text 1")),
        "the plan's first row opens the viewport where the block ends: {past:?}"
    );
    Ok(())
}

// region:    --- Test Support

/// The pane's painted rows for one scroll state: the viewport's rows, trailing
/// blanks trimmed.
fn painted_rows(
    coord: &mut RuntimeCoordinator,
    following_tail: bool,
    offset: usize,
) -> Result<Vec<String>> {
    let terminal =
        render_transcript_pane_to_backend(coord, PANE_COLUMNS, PANE_ROWS, following_tail, offset);
    let width = PANE_COLUMNS - 2;
    Ok((0..PANE_ROWS)
        .map(|y| {
            (0..width)
                .map(|x| cell_symbol(&terminal, x, y))
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect())
}

// endregion: --- Test Support

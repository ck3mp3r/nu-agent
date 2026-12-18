//! The pane's boot frame: the banner the session opens with, as chrome.

use super::*;

use crate::test_support::shows_boot_banner;
use agnt_render::transcript::entry::STARTUP_LOGOS;

/// WHEN the pane boots, THEN the banner SHALL be the pane's chrome and not a
/// transcript item, and the plan's first block SHALL open on its own bled margin
/// one blank row under the logo: one surface, one blank, no rule.
#[test]
fn test_boot_banner_is_chrome_with_one_blank_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = RuntimeCoordinator::new(40, 20, None);
    coord.state.show_startup_logo();
    coord
        .state
        .transcript
        .push_entry(user_entry("the first message"));
    let logo = STARTUP_LOGOS.first().ok_or("the pool holds a logo")?;
    assert!(!logo.is_empty(), "the pool's logo carries rows");

    // -- Exec
    let terminal = render_transcript_pane_to_backend(&mut coord, 40, 20, true, 0);

    // -- Check: the banner is no item of the transcript.
    let banners = coord
        .state
        .transcript
        .entries()
        .iter()
        .filter(|entry| matches!(entry, TranscriptEntry::Banner(_)))
        .count();
    assert_eq!(banners, 0, "the banner is chrome, not an item");

    // -- Check: the logo painted, then its own blank, then the plan's row 0.
    let row_text = |y: u16| -> String { (0..38).map(|x| cell_symbol(&terminal, x, y)).collect() };
    let painted: Vec<String> = (0..20u16).map(row_text).collect();
    assert!(
        painted.iter().any(|row| row.contains("│ n │")),
        "the pane paints the logo: {painted:?}"
    );
    let first_plan = (0..20u16)
        .find(|y| row_text(*y).contains("the first message"))
        .ok_or_else(|| format!("the plan paints its first row: {painted:?}"))?;
    assert!(
        first_plan > 0,
        "the plan's first row stands under the banner: {painted:?}"
    );
    let margin = row_text(first_plan - 1);
    assert_eq!(
        margin.trim_end(),
        "╎",
        "the block opens on its own bled margin under the banner: {margin:?}"
    );
    let blank = row_text(first_plan - 2);
    assert!(
        blank.trim().is_empty(),
        "the banner closes on one blank row: {blank:?}"
    );
    let behind = row_text(first_plan - 3);
    assert!(
        !behind.trim().is_empty(),
        "the banner stands directly above its blank: {behind:?}"
    );
    Ok(())
}

/// WHEN the session boundary clears the transcript, THEN the boot chrome SHALL go
/// with it: the banner belongs to the session that opened with it.
#[test]
fn test_boot_chrome_leaves_with_the_transcript_it_opened() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = RuntimeCoordinator::new(40, 20, None);
    coord.state.show_startup_logo();

    // -- Exec
    coord.state.clear_transcript();

    // -- Check
    assert!(
        !shows_boot_banner(&coord.state),
        "the cleared session leaves no banner behind"
    );
    Ok(())
}

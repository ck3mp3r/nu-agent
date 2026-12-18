//! The session's first frame: the banner the pane opens with.

// region:    --- Modules

use agnt_render::transcript::entry::STARTUP_LOGOS;

use super::super::support::{quit, regions};
use super::Result;
use super::fixtures::{host, quit_on_ctrl_c};

// endregion: --- Modules

// region:    --- Boot

/// WHEN the host boots, THEN the banner SHALL close on ONE blank row: the logo's
/// rows, then the block's own empty row, and the first transcript row below it.
#[test]
fn test_host_boot_banner_closes_on_one_blank_row() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    let logo = STARTUP_LOGOS.first().ok_or("the pool holds a logo")?;
    let logo_rows: Vec<String> = logo.lines().map(|row| row.trim().to_string()).collect();
    let last_logo = logo_rows.last().ok_or("the logo has a row")?.clone();
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check: the boot paint is the first block of the cycle, and it carries the
    // logo's rows, then the blank row, and nothing else of the logo below it.
    let stream = regions(&writer.painted());
    let boot = stream.first().ok_or("the boot paints a block")?;
    let rows = &boot.rows;
    let blank = rows.last().ok_or("the banner paints rows")?;
    assert!(
        blank.trim().is_empty(),
        "the banner block closes on a blank row: {rows:?}"
    );
    assert_eq!(
        rows.len(),
        logo_rows.len() + 1,
        "the logo's own rows and the one blank: {rows:?}"
    );
    let above = rows
        .iter()
        .rev()
        .nth(1)
        .ok_or("the banner paints a row above the blank")?;
    assert_eq!(
        above.trim(),
        last_logo,
        "the blank stands directly under the logo: {rows:?}"
    );
    Ok(())
}

// endregion: --- Boot

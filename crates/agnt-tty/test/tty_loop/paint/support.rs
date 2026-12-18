//! The paint suite's shared walk: every erase checked against the row the region before it
//! left the live block standing on.
//!
//! It reads a recorded stream the way the terminal would, so a paint that climbs, drifts, or
//! leaves a row behind fails on the row it wrote rather than on a stored count.

use crate::tty_loop::paint::{block_rows, origin_below, origin_live};
use crate::tty_loop::test::support::{Opened, Region, regions};

// region:    --- Drivers

/// WHEN a scripted run repaints, THEN every escape in the stream opens a region and every
/// erase addresses the row the region below it starts on.
pub(crate) fn assert_origin_chain(
    painted: &str,
    columns: u16,
    pane_rows: u16,
) -> core::result::Result<(), Box<dyn std::error::Error>> {
    for legacy in ["\x1b[0J", "\x1b[A"] {
        assert!(
            !painted.contains(legacy),
            "{legacy:?} is not part of the paint"
        );
    }
    let opened = regions(painted);
    assert!(
        opened
            .iter()
            .all(|region| region.rows.iter().all(|row| !row.contains('\x1b'))),
        "every escape opens a region, so nothing else is written"
    );
    assert_origins(&opened, columns, pane_rows, 0)
}

/// Walk `opened` from `from` and check every erase against the row the region before it left
/// the live block standing on.
///
/// The regions before the first resize are the boot banner's, painted at whatever width the
/// surface probed: they are the only ones whose width the caller does not name, so a run
/// starts the walk at its own first clear.
pub(crate) fn assert_origins(
    opened: &[Region],
    columns: u16,
    pane_rows: u16,
    from: usize,
) -> core::result::Result<(), Box<dyn std::error::Error>> {
    let pane = usize::from(pane_rows);
    let start = opened
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, region)| region.opened == Opened::Clear)
        .map(|(index, _)| index)
        .ok_or("the resize's clear")?;
    let mut origin = 1;
    for region in &opened[start..] {
        let rows = block_rows(&region.rows.join("\n"), columns);
        match region.opened {
            Opened::Clear => origin = origin_below(1, rows, pane),
            Opened::Erase(row) => {
                assert_eq!(
                    row, origin,
                    "the erase stands on the row the region starts on: {:?}",
                    region.rows
                );
                assert!(
                    (1..=pane).contains(&row),
                    "the erase addresses a row of the pane: {row} of {pane}"
                );
                origin = if region.left_behind {
                    origin_below(row, rows, pane)
                } else {
                    origin_live(row, rows, pane)
                };
            }
        }
    }
    Ok(())
}

// endregion: --- Drivers

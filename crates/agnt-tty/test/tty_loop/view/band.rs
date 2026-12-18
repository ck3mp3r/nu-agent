//! The render-stats band: the data row of counters, the legend that decodes it,
//! the right alignment, and the leading-segment drop both rows obey.

use crate::tty_loop::view::view_stats_band;

use super::support::{paint, right_aligned, stats_band};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The data row's segments, in paint order.
const DATA_SEGMENTS: [&str; 5] = [
    "tokens: 1540",
    "window: 10000",
    "cost: $0.042",
    "queued: 2",
    "live: 3",
];

/// The legend's segments, in the data row's order. Duplicated here on purpose: the
/// test pins the drawer's decoding, so a changed legend fails.
const LEGEND_SEGMENTS: [&str; 5] = [
    "tokens: newest call total",
    "window: model context window",
    "cost: session spend",
    "queued: prompts behind the turn",
    "live: entries still growing",
];

/// The columns a band holds in full: wider than the legend.
const FULL: u16 = 200;

/// The columns a band at a narrow terminal holds: fewer than its data row needs.
const NARROW: u16 = 40;

/// The separator the rows join their segments with.
const SEPARATOR: &str = " · ";

// endregion:    --- Fixtures

// region:    --- Rows

/// WHEN the band paints at a width that holds every segment, THEN the data row sits
/// above the legend, each right-aligned inside the paint width and in paint order.
#[test]
fn test_view_stats_band_paints_the_data_row_above_its_legend() -> Result<()> {
    // -- Setup & Fixtures
    let width = usize::from(FULL);

    // -- Exec
    let rows = view_stats_band(&stats_band(), FULL, &paint());

    // -- Check
    assert_eq!(
        rows,
        vec![
            right_aligned(&DATA_SEGMENTS.join(SEPARATOR), width),
            right_aligned(&LEGEND_SEGMENTS.join(SEPARATOR), width),
        ]
    );
    Ok(())
}

/// WHEN the legend paints, THEN it decodes every counter the data row carries, in
/// that row's order — one `<name>: <meaning>` segment per counter.
#[test]
fn test_view_stats_band_legend_decodes_every_counter_in_order() -> Result<()> {
    // -- Setup & Fixtures
    let rows = view_stats_band(&stats_band(), FULL, &paint());
    let legend = rows.get(1).ok_or("a legend row")?;

    // -- Exec
    let decoded: Vec<&str> = legend.trim_start().split(SEPARATOR).collect();

    // -- Check
    assert_eq!(
        decoded.len(),
        DATA_SEGMENTS.len(),
        "one decoding per counter: {legend:?}"
    );
    for (index, segment) in DATA_SEGMENTS.iter().enumerate() {
        let name = segment.split(':').next().ok_or("a counter name")?;
        assert!(
            decoded[index].starts_with(&format!("{name}: ")),
            "the legend decodes {name} in the data row's order: {legend:?}"
        );
    }
    Ok(())
}

// endregion:    --- Rows

// region:    --- Fit

/// WHEN the paint width is narrower than a row, THEN that row drops its leading
/// segments until what is left fits: the tail stays.
#[test]
fn test_view_stats_band_drops_leading_segments_until_the_row_fits() -> Result<()> {
    // -- Setup & Fixtures
    let width = usize::from(NARROW);

    // -- Exec
    let rows = view_stats_band(&stats_band(), NARROW, &paint());

    // -- Check
    assert_eq!(
        rows.first().map(String::as_str),
        Some(right_aligned(&DATA_SEGMENTS[2..].join(SEPARATOR), width).as_str()),
        "the leading counters drop and the tail stays: {rows:?}"
    );
    assert_eq!(
        rows.get(1).map(String::as_str),
        Some(right_aligned(LEGEND_SEGMENTS[4], width).as_str()),
        "the legend drops its own leading segments: {rows:?}"
    );
    Ok(())
}

/// WHEN only a row's tail segment fits, THEN that row keeps exactly the tail.
#[test]
fn test_view_stats_band_keeps_only_the_tail_when_the_row_narrows() -> Result<()> {
    // -- Setup & Fixtures: exactly the data row's tail segment, and no room for the
    // legend's own tail.
    let width = u16::try_from(DATA_SEGMENTS[4].len())?;

    // -- Exec
    let rows = view_stats_band(&stats_band(), width, &paint());

    // -- Check
    assert_eq!(rows, vec![DATA_SEGMENTS[4]]);
    Ok(())
}

/// WHEN not even a row's tail segment fits, THEN that row paints nothing, so the
/// band leaves the terminal's own row as it was.
#[test]
fn test_view_stats_band_paints_no_row_that_cannot_fit_its_tail() -> Result<()> {
    // -- Setup & Fixtures
    let width = u16::try_from(DATA_SEGMENTS[4].len() - 1)?;

    // -- Exec
    let rows = view_stats_band(&stats_band(), width, &paint());

    // -- Check
    assert!(rows.is_empty(), "no row fits, so none paints: {rows:?}");
    Ok(())
}

// endregion:    --- Fit

// region:    --- Absent counters

/// WHEN the loop holds none of the session's counters, THEN the data row says so
/// instead of printing a number no call reported.
#[test]
fn test_view_stats_band_states_the_counters_it_does_not_hold() -> Result<()> {
    // -- Setup & Fixtures
    let band = crate::tty_loop::status::StatsBand {
        tokens: None,
        window: None,
        cost: None,
        queued: 0,
        live: 0,
    };

    // -- Exec
    let rows = view_stats_band(&band, FULL, &paint());

    // -- Check
    let data = rows.first().ok_or("a data row")?;
    assert!(data.contains("tokens: unreported"), "{data:?}");
    assert!(data.contains("window: unknown"), "{data:?}");
    assert!(data.contains("cost: unpriced"), "{data:?}");
    Ok(())
}

/// WHEN some call was not fully priced, THEN the money is marked a lower bound: the
/// band never claims a total the runtime did not report.
#[test]
fn test_view_stats_band_marks_a_partial_price() -> Result<()> {
    // -- Setup & Fixtures
    let band = crate::tty_loop::status::StatsBand {
        cost: Some(agnt_render::footer::CostTotal {
            total: 0.042,
            lower_bound: true,
        }),
        ..stats_band()
    };

    // -- Exec
    let rows = view_stats_band(&band, FULL, &paint());

    // -- Check
    let data = rows.first().ok_or("a data row")?;
    assert!(data.contains("cost: $0.042+"), "{data:?}");
    Ok(())
}

// endregion:    --- Absent counters

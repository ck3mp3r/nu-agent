use chrono::TimeZone;

use crate::catalog::SessionDay;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The day `year`-`month`-`date` holds in the reader's zone: local noon resolves to
/// it in every zone in use.
fn day(year: i32, month: u32, date: u32) -> Result<SessionDay> {
    let noon = chrono::Local
        .with_ymd_and_hms(year, month, date, 12, 0, 0)
        .single()
        .ok_or("should resolve local noon")?;
    Ok(SessionDay::of(noon.with_timezone(&chrono::Utc)))
}

// endregion: --- Fixtures

/// WHEN a day is read against the current one, THEN the head names today and
/// yesterday, shortens a day of the current year, and carries the year for any
/// earlier one.
#[test]
fn test_catalog_session_day_label_reads_relative_to_today() -> Result<()> {
    // -- Setup & Fixtures
    let today = day(2025, 10, 31)?;

    // -- Exec & Check
    assert_eq!(today.label(today), "Today");
    assert_eq!(day(2025, 10, 30)?.label(today), "Yesterday");
    assert_eq!(day(2025, 9, 30)?.label(today), "Sep 30");
    assert_eq!(day(2024, 9, 30)?.label(today), "Sep 30, 2024");
    Ok(())
}

/// WHEN a day keys a group of rows, THEN the key is the calendar date, so two rows
/// of one day group under one head.
#[test]
fn test_catalog_session_day_key_is_the_calendar_date() -> Result<()> {
    // -- Setup & Fixtures
    let day = day(2025, 9, 30)?;

    // -- Exec
    let key = day.key();

    // -- Check
    assert_eq!(key, "2025-09-30");
    assert_eq!(key, day.key(), "the key derives twice the same");
    Ok(())
}

/// WHEN a clock reading names a day, THEN the day is the one the stamp falls on in
/// the reader's own zone.
#[test]
fn test_catalog_session_day_at_reads_the_clock() -> Result<()> {
    // -- Setup & Fixtures
    let now = chrono::Utc::now();
    let millis = u128::try_from(now.timestamp_millis())?;

    // -- Exec
    let read = SessionDay::at(millis);

    // -- Check
    assert_eq!(read, SessionDay::of(now), "the reading and the stamp agree");
    Ok(())
}

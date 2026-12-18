//! The calendar day a session's last activity falls on, in the reader's own zone.
//!
//! A session picker groups its rows by day, so the day is two data: the section key
//! the rows are grouped by, and the head a group draws — today and yesterday by
//! name, an earlier day by its date. Both surfaces read the one derivation, so their
//! session heads cannot drift apart.

use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};

// region:    --- Types

/// The local calendar day a session's last activity falls on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionDay(NaiveDate);

// endregion: --- Types

// region:    --- Constructors

impl SessionDay {
    /// The day `timestamp` falls on, in the reader's zone.
    pub fn of(timestamp: DateTime<Utc>) -> Self {
        Self(timestamp.with_timezone(&Local).date_naive())
    }

    /// The day the millisecond clock reading `now_millis` falls on, in the reader's
    /// zone. A reading no calendar reaches falls back to the epoch, which no session
    /// ever records.
    pub fn at(now_millis: u128) -> Self {
        i64::try_from(now_millis)
            .ok()
            .and_then(DateTime::from_timestamp_millis)
            .map_or_else(|| Self(NaiveDate::default()), Self::of)
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl SessionDay {
    /// The section key the day's rows are grouped by.
    pub fn key(self) -> String {
        self.0.to_string()
    }

    /// The head the day draws, read against the current day: today and yesterday by
    /// name, the current year without it, an earlier year with it.
    pub fn label(self, today: Self) -> String {
        if self.0 == today.0 {
            "Today".to_string()
        } else if today.0.pred_opt() == Some(self.0) {
            "Yesterday".to_string()
        } else if self.0.year() == today.0.year() {
            self.0.format("%b %d").to_string()
        } else {
            self.0.format("%b %d, %Y").to_string()
        }
    }
}

// endregion: --- Accessors

//! The surface selection the `--log-format` flag names.
//!
//! Two facts travel together because two mode builders hand both to one
//! constructor: the terminal the log paints on, and the shape of the lines it
//! writes. A container reads neither a painted row nor a spinner, so the pair is
//! one decision — what surface this run's log is.

use crate::policy::SurfaceKind;

// region:    --- Types

/// The line shape a log surface writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// The painted rows: the text surface's prose, coloured when a terminal takes
    /// it.
    Text,
    /// One JSON object per line, for a collector that indexes fields.
    Json,
}

/// The surface a run paints its log on: the terminal it writes to, the shape of
/// the lines it writes, and the kind of log it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogSurface {
    is_tty: bool,
    format: LogFormat,
    kind: SurfaceKind,
}

// endregion: --- Types

// region:    --- LogFormat: Impls

impl LogFormat {
    /// The format a flag value names, or `None` when it names none.
    ///
    /// The flag's text is read here and nowhere else: every consumer holds the
    /// parsed format, so no format decision parses a string.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "text" => Some(Self::Text),
            "json" => Some(Self::Json),
            _ => None,
        }
    }
}

// endregion: --- LogFormat: Impls

// region:    --- LogSurface: Impls

impl LogSurface {
    /// The standing log's surface: the promptless stream of what peers ask this
    /// agent, written to `is_tty`'s terminal in `format`'s shape.
    pub fn standing(is_tty: bool, format: LogFormat) -> Self {
        Self {
            is_tty,
            format,
            kind: SurfaceKind::Standing,
        }
    }

    /// One turn's paint: the surface a single prompt is answered on.
    pub fn single_turn(is_tty: bool, format: LogFormat) -> Self {
        Self {
            is_tty,
            format,
            kind: SurfaceKind::SingleTurn,
        }
    }

    /// Whether stderr is a terminal: the whole colour and spinner decision, so a
    /// container logs escape-free without a second switch to keep in step.
    pub fn is_tty(self) -> bool {
        self.is_tty
    }

    /// The line shape this surface writes.
    pub fn format(self) -> LogFormat {
        self.format
    }

    /// The kind of log this surface is: the standing log, or one turn's paint.
    ///
    /// The standing log folds a turn's cost into one row and drops the rail's own
    /// timing line; one turn's paint prints each call's row and the live rail, as
    /// it always has.
    pub fn kind(self) -> SurfaceKind {
        self.kind
    }
}

// endregion: --- LogSurface: Impls

// region:    --- Tests

#[cfg(test)]
#[path = "../test/log_format.rs"]
mod log_format_test;

// endregion: --- Tests

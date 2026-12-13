//! The compaction lines the JSON surface states.

use std::io::Write;

use agnt_kernel::CompactionRecord;

use super::{JsonLogRenderer, LogDetail, LogEvent, LogLevel};

impl<W: Write> JsonLogRenderer<W> {
    /// The compaction lines: the sweep's own pipeline, one line per state.
    ///
    /// `Requested` and `SummaryChunk` draw nothing: the sweep's start, end and
    /// failure are the states a reader acts on, and the streamed deltas are the
    /// summary the completion line already carries.
    pub(super) fn draw_compaction(&mut self, record: &CompactionRecord) {
        match record {
            CompactionRecord::Started { .. } => {
                self.push(LogEvent::Compaction, LogLevel::Info, LogDetail::default())
            }
            CompactionRecord::Completed { summary, .. } => self.push(
                LogEvent::Compaction,
                LogLevel::Info,
                LogDetail {
                    content: Some(summary.clone()),
                    ..Default::default()
                },
            ),
            CompactionRecord::Failed { message, .. } => self.push(
                LogEvent::Compaction,
                LogLevel::Error,
                LogDetail {
                    content: Some(message.clone()),
                    ..Default::default()
                },
            ),
            CompactionRecord::Uncompacted { .. } => {
                self.push(LogEvent::Compaction, LogLevel::Warn, LogDetail::default())
            }
            CompactionRecord::Requested { .. } | CompactionRecord::SummaryChunk { .. } => {}
        }
    }
}

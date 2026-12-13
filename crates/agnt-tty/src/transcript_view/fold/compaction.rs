//! The compaction block: its call line and the summary it streams.
//!
//! One task line per sweep, pushed once and moved to its terminal status in
//! place. The summary streams into one prose entry, and the completion's merged
//! summary replaces that entry: the streamed text was provisional.

use agnt_kernel::{CompactionRecord, CompactionSource, PromptStamps, SummaryStage};
use agnt_render::transcript::entry::{TaskEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::renderer::ItemStatus;

use super::TranscriptFold;
use crate::renderer::compaction_source_text;

// region:    --- Types

/// The name a compaction line carries, as this drawer words it.
const COMPACTION_TASK: &str = "Compaction";

/// The source label this drawer gives a replayed compaction.
///
/// The store keeps the summary, not where the sweep came from, so the drawer
/// names that row itself.
const HISTORY_SOURCE: &str = "history";

// endregion: --- Types

// region:    --- Compaction

impl TranscriptFold {
    pub(super) fn fold_compaction(&mut self, record: &CompactionRecord) {
        match record {
            CompactionRecord::Requested { .. } => {}
            CompactionRecord::Started { source } => self.open_task(source_label(Some(*source))),
            // A split turn streams two passes into one block: the history pass is
            // the primary text, and the completion's merged summary carries the
            // turn-prefix pass.
            CompactionRecord::SummaryChunk {
                stage: SummaryStage::TurnPrefix,
                ..
            } => {}
            CompactionRecord::SummaryChunk {
                source, aggregated, ..
            } => {
                self.open_task(source_label(Some(*source)));
                let index = match self.summary_start {
                    Some(index) => index,
                    None => {
                        let facts = PromptStamps::default();
                        let index = self.push_message(MessageRole::Assistant, "", &facts);
                        self.summary_start = Some(index);
                        index
                    }
                };
                if let Some(TranscriptEntry::Message(message)) = self.entries.get_mut(index) {
                    message.markdown = aggregated.trim().to_string();
                }
            }
            CompactionRecord::Completed { source, summary } => {
                let label = source_label(*source);
                self.open_task(label);
                self.close_task(label, ItemStatus::Done);
                // The completion's summary is the canonical text: the streamed
                // block it replaces leaves the transcript.
                if let Some(start) = self.summary_start.take() {
                    self.truncate(start);
                }
                let body = if summary.trim().is_empty() {
                    "(empty summary)"
                } else {
                    summary.as_str()
                };
                let facts = PromptStamps::default();
                self.push_message(MessageRole::Assistant, body, &facts);
            }
            CompactionRecord::Failed { source, message } => {
                let label = source_label(Some(*source));
                self.open_task(label);
                self.close_task(label, ItemStatus::Failed);
                self.push_notice(format!("Compaction failed deterministically: {message}"));
            }
            CompactionRecord::Uncompacted { source } => {
                let label = source_label(Some(*source));
                self.close_task(label, ItemStatus::Done);
                self.push_notice(
                    "Compaction undone: the restored messages are the context the next turn runs on"
                        .to_string(),
                );
            }
        }
    }

    /// Open the compaction's call line once.
    fn open_task(&mut self, label: &str) {
        let present = self.entries.iter().any(|entry| {
            matches!(
                entry,
                TranscriptEntry::Task(task)
                    if task.summary == label && task.status == ItemStatus::InProgress
            )
        });
        if present {
            return;
        }
        self.push(TranscriptEntry::Task(TaskEntry {
            name: COMPACTION_TASK.to_string(),
            summary: label.to_string(),
            status: ItemStatus::InProgress,
        }));
    }

    /// Move the compaction's call line to `status` in place.
    fn close_task(&mut self, label: &str, status: ItemStatus) {
        for entry in self.entries.iter_mut().rev() {
            if let TranscriptEntry::Task(task) = entry
                && task.summary == label
                && task.status == ItemStatus::InProgress
            {
                task.status = status;
                return;
            }
        }
    }
}

// endregion: --- Compaction

// region:    --- Support

/// The label this drawer prints for a compaction's source.
fn source_label(source: Option<CompactionSource>) -> &'static str {
    match source {
        Some(source) => compaction_source_text(source),
        None => HISTORY_SOURCE,
    }
}

// endregion: --- Support

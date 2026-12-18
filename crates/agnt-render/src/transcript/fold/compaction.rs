//! The compaction block: its call line and the summary it streams.
//!
//! One task line per sweep, pushed once and moved to its terminal status in
//! place. The summary streams into one prose entry, and the completion's merged
//! summary replaces that entry: the streamed text was provisional.

use agnt_kernel::{CompactionRecord, CompactionSource, PromptStamps, SummaryStage};

use super::{FoldReport, TranscriptFold, TranscriptList};
use crate::transcript::entry::{TaskEntry, TranscriptEntry};
use crate::transcript::ir::MessageRole;
use crate::transcript::markdown::unwrap_single_fenced_block;
use crate::transcript::renderer::ItemStatus;

// region:    --- Types

/// The name a compaction line carries.
const COMPACTION_TASK: &str = "Compaction";

/// The label a compaction row carries when the record names no source.
///
/// A replayed completion is the case: the store keeps the summary, not where
/// the sweep came from, so the fold names that row itself.
const HISTORY_SOURCE: &str = "history";

// endregion: --- Types

// region:    --- Compaction

impl TranscriptFold {
    pub(super) fn fold_compaction<L>(
        &mut self,
        list: &mut L,
        record: &CompactionRecord,
    ) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        match record {
            CompactionRecord::Requested { .. } => FoldReport::NONE,
            CompactionRecord::Started { source } => {
                self.open_task(list, source_label(Some(*source)))
            }
            // A split turn streams two passes into one block: the history pass is
            // the primary text, and the completion's merged summary carries the
            // turn-prefix pass.
            CompactionRecord::SummaryChunk {
                stage: SummaryStage::TurnPrefix,
                ..
            } => FoldReport::NONE,
            CompactionRecord::SummaryChunk {
                source, aggregated, ..
            } => {
                // An empty delta is not content: nothing opens on it.
                if aggregated.trim().is_empty() {
                    return FoldReport::NONE;
                }
                let opened = self.open_task(list, source_label(Some(*source)));
                let index = match list.summary_start() {
                    Some(index) => index,
                    None => {
                        let index = self.push_open_message(
                            list,
                            MessageRole::Assistant,
                            "",
                            &PromptStamps::default(),
                        );
                        list.set_summary_start(Some(index));
                        index
                    }
                };
                if let Some(TranscriptEntry::Message(message)) = list.entry_mut(index) {
                    message.markdown = unwrap_single_fenced_block(aggregated.trim());
                }
                FoldReport {
                    changed: true,
                    pushed: opened.pushed,
                }
            }
            CompactionRecord::Completed { source, summary } => {
                let label = source_label(*source);
                let opened = self.open_task(list, label);
                self.close_task(list, label, ItemStatus::Done);
                // The completion's summary is the canonical text: the streamed
                // block it replaces leaves the transcript.
                if let Some(start) = list.summary_start() {
                    self.truncate(list, start);
                }
                let body = if summary.trim().is_empty() {
                    "(empty summary)"
                } else {
                    summary.as_str()
                };
                let facts = PromptStamps::default();
                let pushed = self.push_message(
                    list,
                    MessageRole::Assistant,
                    &unwrap_single_fenced_block(body),
                    &facts,
                );
                FoldReport {
                    changed: true,
                    pushed: opened.pushed || pushed.pushed,
                }
            }
            CompactionRecord::Failed { source, message } => {
                let label = source_label(Some(*source));
                self.open_task(list, label);
                self.close_task(list, label, ItemStatus::Failed);
                self.push_notice(
                    list,
                    format!("Compaction failed deterministically: {message}"),
                )
            }
            CompactionRecord::Uncompacted { source } => {
                self.close_task(list, source_label(Some(*source)), ItemStatus::Done);
                self.push_notice(
                    list,
                    "Compaction undone: the restored messages are the context the next turn runs on"
                        .to_string(),
                )
            }
        }
    }

    /// Open the compaction's call line once.
    fn open_task<L>(&mut self, list: &mut L, label: &str) -> FoldReport
    where
        L: TranscriptList + ?Sized,
    {
        let present = (0..list.entries_len()).any(|index| {
            matches!(
                list.entry(index),
                Some(TranscriptEntry::Task(task))
                    if task.summary == label && task.status == ItemStatus::InProgress
            )
        });
        if present {
            return FoldReport::NONE;
        }
        self.push_open(
            list,
            TranscriptEntry::Task(TaskEntry {
                name: COMPACTION_TASK.to_string(),
                summary: label.to_string(),
                status: ItemStatus::InProgress,
            }),
        );
        FoldReport::PUSHED
    }

    /// Move the compaction's call line to `status` in place.
    fn close_task<L>(&mut self, list: &mut L, label: &str, status: ItemStatus)
    where
        L: TranscriptList + ?Sized,
    {
        let found = (0..list.entries_len()).rev().find(|&index| {
            matches!(
                list.entry(index),
                Some(TranscriptEntry::Task(task))
                    if task.summary == label && task.status == ItemStatus::InProgress
            )
        });
        let Some(index) = found else {
            return;
        };
        if let Some(TranscriptEntry::Task(task)) = list.entry_mut(index) {
            task.status = status;
        }
        // The sweep has ended: its call line is final.
        self.close(index);
    }
}

// endregion: --- Compaction

// region:    --- Support

/// The label a compaction's source prints.
fn source_label(source: Option<CompactionSource>) -> &'static str {
    match source {
        Some(CompactionSource::Auto) => "auto",
        Some(CompactionSource::Manual) => "slash",
        None => HISTORY_SOURCE,
    }
}

// endregion: --- Support

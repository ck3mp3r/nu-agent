//! The tool entry: one call, the displays it acquires, and the rows it draws.

use agnt_kernel::ToolCall;
use agnt_kernel::builtin::{BuiltinKind, ToolKind};

use crate::tool_view::ToolView;
use crate::transcript::ir::{ContentLine, Display, RowSurface};
use crate::transcript::renderer::ItemStatus;

// region:    --- Types

/// One tool call: identity, typed payload, and the displays it acquires over
/// its life.
///
/// The entry carries no classification of its own: what the call is, and how it
/// draws, is derived from the call on use ([`agnt_kernel::ToolCall::kind`]), the
/// same way the call line and the card are. A stored copy could drift from the
/// name it was classified from.
///
/// The timing slot is the producer's fact, never a render: how long the call
/// took, set when the completion record lands. Nothing derives a reading while
/// the call runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEntry {
    pub call: ToolCall,
    /// The permission-gate display, set in place while the call waits for a
    /// decision.
    pub preview: Option<Display>,
    /// The completion display, set in place when the call finishes.
    pub result: Option<Display>,
    pub status: ItemStatus,
    /// How long the call took, as the producer measured it. `None` while the call
    /// runs, and on a replayed session.
    pub elapsed_millis: Option<u64>,
}

// endregion: --- Types

impl ToolEntry {
    /// The display the entry renders, if it has one: the completion result, else
    /// the preview, which shows while the call is pending and persists when the
    /// completion carries no display of its own.
    pub fn display(&self) -> Option<&Display> {
        self.result.as_ref().or(self.preview.as_ref())
    }

    /// The rows every surface draws for this call: the tool's identity and the
    /// entry's summary, or the compact identity rail when the content under the
    /// row takes the rail's place; a call that draws no body under its rail
    /// splits into a name line and the arrowed payload line beneath it. A
    /// settled call that the producer measured carries the measure as one muted
    /// segment; the `nu` rail keeps it in its own summary.
    ///
    /// One composition, composed by the entry, so the same record cannot draw a
    /// different call row where its measure is known: the pane widget, the ANSI
    /// drawer, and the plain baseline all print these rows.
    pub fn call_rows(&self) -> Vec<ContentLine> {
        let measure = self.measure_text();
        let carries_content = self.display().is_some();
        self.call
            .call_rows(carries_content, &self.call_summary(), measure.as_deref())
    }
}

// region:    --- Support

impl ToolEntry {
    /// The band this call's card opened, where the display the entry shows now
    /// names none of its own.
    ///
    /// The preview is the card the gate held the call on: a display of a banded
    /// kind painted its rows on a surface, and the completion that replaced that
    /// body with a surface-less one does not un-open it. Read on use, and only
    /// where the current display names no surface, so a card that never banded
    /// stays flush and the common case pays no projection.
    pub(crate) fn card_band(&self) -> Option<RowSurface> {
        self.preview
            .as_ref()?
            .project_lines()
            .into_iter()
            .find_map(|line| line.surface)
    }

    /// The summary this entry's rows carry after the tool's identity: the entry's
    /// own timing line when it derives one, and the call's own text otherwise.
    ///
    /// The entry owns the timing line because it is the one holder that knows the
    /// producer's measure: a surface composing the summary itself would invent a
    /// reading where the measure is known, drawing one row on one surface and
    /// another on the next — the drift this source closes. One source, one row.
    fn call_summary(&self) -> String {
        self.nu_summary().unwrap_or_else(|| self.call.call_text())
    }

    /// The measure segment this entry's row carries: `⏱ {formatted}` when the
    /// producer settled the call with a measure and the call is not a `nu`
    /// call — that rail's own summary already carries the measure.
    fn measure_text(&self) -> Option<String> {
        if self.call.kind() == ToolKind::Builtin(BuiltinKind::Nu) {
            return None;
        }
        Some(format!("⏱ {}", Self::format_elapsed(self.elapsed_millis?)))
    }

    /// The `nu` rail's summary: the time the command took, when the producer
    /// measured it.
    ///
    /// The elapsed is a settle-time fact: a call that carries a measure prints it
    /// alone, and one that carries none — the call still running, at the gate, or
    /// a replayed session, which keeps no timing — prints no rail-side timing at
    /// all. Nothing is derived while the call runs, and the bound the executor
    /// allows the command is never a reading.
    ///
    /// `None` when the entry is not a `nu` call naming a command that carries a
    /// measure: that rail has no timing line to draw, so its row keeps the
    /// drawer's own summary.
    pub(crate) fn nu_summary(&self) -> Option<String> {
        if self.call.kind() != ToolKind::Builtin(BuiltinKind::Nu) {
            return None;
        }
        self.call.nu_command()?;
        let elapsed = self.elapsed_millis?;
        Some(format!("⏱ {}", Self::format_elapsed(elapsed)))
    }

    /// One elapsed measure as the rail shows it: milliseconds under a second,
    /// tenths of a second under a minute, then whole minutes and seconds.
    ///
    /// The unit is chosen by magnitude, never by a caller's hint: a reader
    /// compares two rails by their numbers, so one spelling per magnitude keeps
    /// that comparison honest. The measure's owner formats it; no free function
    /// spells a rail's time.
    pub(crate) fn format_elapsed(millis: u64) -> String {
        if millis < 1_000 {
            return format!("{millis}ms");
        }
        if millis < 60_000 {
            return format!("{}.{:01}s", millis / 1_000, (millis % 1_000) / 100);
        }
        let seconds = millis / 1_000;
        format!("{}m{:02}s", seconds / 60, seconds % 60)
    }
}

// endregion: --- Support

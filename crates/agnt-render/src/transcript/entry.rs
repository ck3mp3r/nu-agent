//! Generic transcript entries: the store's data model.
//!
//! One entry per fact. A tool call is ONE [`ToolEntry`] for its whole life —
//! the entry carries the permission-gate `preview` and the completion
//! `result` in place, so no companion block is pushed.

use super::ir::{ContentLine, Display, MessageRole, NoticeKind, RowSurface, Span, StyleHint};
use super::markdown::render_markdown_lines;
use super::renderer::ItemStatus;
use agnt_kernel::ToolCall;
use agnt_kernel::builtin::{BuiltinKind, ToolKind};
use chrono::{DateTime, Local};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::footer::front_truncate_slug;
use crate::tool_view::ToolView;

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

/// User or assistant prose — raw markdown, projected at render width, plus the
/// footer facts the entry's producer holds.
///
/// The three footer slots carry exactly what their producer knows and nothing
/// else: no fallback fill, no invented value. A slot stays `None` where the fact
/// is unknown or was never recorded (a `0` stamp, an empty or whitespace
/// identity is unknown), so an entry whose three slots are `None` renders
/// footerless.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEntry {
    pub role: MessageRole,
    pub markdown: String,
    /// When the entry was made, in Unix milliseconds. `i64`, the storage
    /// engine's own stamp type: no casts between the two.
    pub timestamp_millis: Option<i64>,
    /// The model identity the entry was produced with, as recorded.
    pub model: Option<String>,
    /// The agent identity the entry was produced with, as recorded.
    pub agent: Option<String>,
}

/// The facts a prose entry's footer shows: who answered, with which model, and
/// when.
///
/// The facts are the entry's own, carried verbatim from the record that
/// produced it, so a live prompt and a replayed one carry the same values. How
/// they read is the render layer's business, so the composition is derived here
/// on use, once: `agent · model · stamp` in that ruled order, each segment
/// present only when its fact renders, and an absent segment leaves no
/// separator behind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FooterFacts {
    /// The agent identity the entry was produced with, as recorded.
    pub agent: Option<String>,
    /// The model identity the entry was produced with, as recorded.
    pub model: Option<String>,
    /// When the entry was made, in Unix milliseconds.
    pub timestamp_millis: Option<i64>,
}

/// A compaction or system notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeEntry {
    pub kind: NoticeKind,
    pub text: String,
}

/// One background task's call line: the task, the subject it works on, and the
/// status its glyph carries.
///
/// One entry for the task's whole life, like [`ToolEntry`]: the line is pushed
/// once, and finishing mutates its `status` in place. What the task produces —
/// a compaction's streamed summary — renders below the line as its own entries,
/// so the call line itself is stable except for its glyph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskEntry {
    /// The task's name, as the line's emphasis: `Compaction`.
    pub name: String,
    /// The subject the task works on, as the line's muted tail: the compaction
    /// source, `auto`.
    pub summary: String,
    /// Where the task stands. The glyph animates from this in place.
    pub status: ItemStatus,
}

/// Centered banner text (e.g. startup ASCII art).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerEntry {
    pub text: String,
}

/// The startup banners a session opens with, embedded at compile time.
///
/// The pool is content data — the text a [`BannerEntry`] carries — so it lives
/// beside the entry, and every surface that opens a session paints the same set
/// in its own vocabulary.
pub const STARTUP_LOGOS: &[&str] = &[include_str!("logos/00.txt")];

/// A model's reasoning rail: the live spinner while the call thinks, then the
/// settled one-liner.
///
/// One entry for a call's whole reasoning, like [`ToolEntry`]: the settle morphs
/// its `status` and fills `thinking` in place, so no companion row is pushed and
/// the spinner never outlives the call. The entry carries no expansion flag and
/// no timing of its own beyond the producer's measure: whether the full text
/// shows is the surface's selection state, and the one-liner reads the call's
/// own elapsed time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReasoningEntry {
    /// Where the reasoning stands. The glyph animates from `InProgress`; the
    /// settle moves it to a terminal status.
    pub status: ItemStatus,
    /// The reasoning text the blocks carried, or `None` while the call streams
    /// and when every block was redacted. The collapsed line's elapsed measure
    /// sits beside it, and the expansion draws this text.
    pub thinking: Option<String>,
    /// Whether the provider withheld the text: the settled line then reads the
    /// withheld placeholder instead of an elapsed measure.
    pub redacted: bool,
    /// How long the call spent thinking, as the producer measured it from its
    /// first reasoning delta to its settle. `None` while the call streams, when
    /// it streamed no delta, and on a replayed session.
    pub elapsed_millis: Option<u64>,
}

/// The label a reasoning rail's one-liner carries: the entry's own word for the
/// row it draws, so every surface prints the same one.
const REASONING_NAME: &str = "Thinking";

impl ToolEntry {
    /// The display the entry renders, if it has one: the completion result
    /// takes over at completion; the preview shows while the call is pending
    /// and persists when the completion carries no display.
    pub fn display(&self) -> Option<&Display> {
        self.result.as_ref().or(self.preview.as_ref())
    }

    /// The row every surface draws for this call: the tool's identity and the
    /// entry's own summary, or the compact identity rail when the content under
    /// the row takes the rail's place. A settled call that the producer measured
    /// carries the measure as one trailing muted segment, beside either form; the
    /// `nu` rail keeps it in its own summary.
    ///
    /// One composition, composed by the entry, so the same record cannot draw a
    /// different call row where its measure is known: the pane widget, the ANSI
    /// drawer, and the plain baseline all print this row.
    pub fn call_row(&self) -> ContentLine {
        let mut line = self
            .call
            .call_row(self.display().is_some(), &self.call_summary());
        if let Some(tail) = self.measure_tail() {
            line.spans.push(Span::new(tail, StyleHint::Muted));
        }
        line
    }
}

impl ReasoningEntry {
    /// The rail's one-liner: the name and, beside it, the elapsed measure the
    /// producer recorded or the withheld placeholder.
    ///
    /// One composition, composed by the entry, so the same record cannot draw a
    /// different rail where its measure is known: the pane widget, the ANSI
    /// drawer, and the plain baseline all print this row.
    pub fn call_row(&self) -> ContentLine {
        let summary = self.summary();
        let mut spans = vec![Span::new(REASONING_NAME.to_string(), StyleHint::Emphasis)];
        if !summary.is_empty() {
            spans.push(Span::new(format!(" · {summary}"), StyleHint::Muted));
        }
        ContentLine::from_spans(spans)
    }

    /// The full thinking text, one content line per source line. A closed rail,
    /// a withheld block, and a call that streamed no delta have no text to draw:
    /// the one-liner is the whole entry.
    pub(crate) fn expansion(&self, expanded: bool) -> Vec<ContentLine> {
        if !expanded {
            return Vec::new();
        }
        let Some(text) = self.thinking.as_deref() else {
            return Vec::new();
        };
        text.lines()
            .map(|line| ContentLine::single(line.to_string(), StyleHint::Muted))
            .collect()
    }

    /// The text a settled line shows after the name: the call's elapsed thinking
    /// time, or the withheld placeholder for a redacted block.
    ///
    /// The elapsed measure is the producer's; formatting it is the drawer's. A
    /// rail that measured nothing — still streaming, or replayed from a store
    /// that keeps no timing — carries no summary at all, so the line is the name
    /// alone.
    pub fn summary(&self) -> String {
        if self.thinking.is_none() && self.redacted {
            return "thinking withheld".to_string();
        }
        self.elapsed_millis
            .map(ToolEntry::format_elapsed)
            .unwrap_or_default()
    }
}

impl TaskEntry {
    /// The row the task's line draws: the task's name in emphasis and the
    /// subject it works on after the `·` separator.
    ///
    /// One composition, composed by the entry, so the same record cannot draw a
    /// different line where its status is known: the pane widget, the ANSI
    /// drawer, and the plain baseline all print this row.
    pub fn call_row(&self) -> ContentLine {
        ContentLine::from_spans(vec![
            Span::new(self.name.clone(), StyleHint::Emphasis),
            Span::new(format!(" · {}", self.summary), StyleHint::Muted),
        ])
    }
}

impl MessageEntry {
    /// Whether the entry has a footer fact to show. False only when its
    /// composition renders nothing: every slot is absent, holds an empty
    /// identity, or the stamp names no instant a calendar can spell. The entry
    /// then renders footerless.
    pub(crate) fn has_footer(&self) -> bool {
        FooterFacts::of_message(self).text().is_some()
    }

    /// This entry's rows at `canvas_width`: its markdown, projected.
    ///
    /// A user turn's rows carry the user surface, so every surface paints the
    /// block the pane paints — the A2A completion rows drawn on the user lane
    /// are user turns and take it too. Assistant prose is untinted and names no
    /// surface.
    pub fn lines(&self, canvas_width: Option<u16>) -> Vec<ContentLine> {
        let lines = render_markdown_lines(&self.markdown, canvas_width);
        match self.role {
            MessageRole::User => lines
                .into_iter()
                .map(|line| line.with_surface(RowSurface::User))
                .collect(),
            MessageRole::Assistant => lines,
        }
    }
}

/// One transcript entry. The store holds these; the render layer consumes
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptEntry {
    Message(MessageEntry),
    Tool(ToolEntry),
    Task(TaskEntry),
    Reasoning(ReasoningEntry),
    Notice(NoticeEntry),
    Banner(BannerEntry),
}

// endregion: --- Types

// region:    --- FooterFacts

impl FooterFacts {
    /// The footer facts a prose entry shows: the user turn's own stamps.
    ///
    /// An assistant reply shows none. Its footer would describe the prompt that
    /// was sent, not the reply the reader is looking at, so the ruled
    /// composition belongs to the user lane alone.
    pub(crate) fn of_message(message: &MessageEntry) -> Self {
        match message.role {
            MessageRole::User => Self {
                agent: message.agent.clone(),
                model: message.model.clone(),
                timestamp_millis: message.timestamp_millis,
            },
            MessageRole::Assistant => Self::default(),
        }
    }

    /// The footer's text: the present facts in the ruled order, or `None` when
    /// no fact renders.
    pub fn text(&self) -> Option<String> {
        let slots = self.present_slots();
        let segments = slots.segments(slots.model);
        (!segments.is_empty()).then(|| segments.join(FOOTER_SEPARATOR))
    }

    /// The footer's row body at `budget` columns: the present facts in the
    /// ruled order, right-aligned to the budget and clipped to it, or `None`
    /// when no fact renders.
    ///
    /// The model takes the flexible remainder — the agent and the stamp hold
    /// verbatim, each separator is paid first, and the model's slug is shaped
    /// by [`front_truncate_slug`] to what is left; a model the width leaves
    /// nothing of drops, so no dangling separator remains. A composition wider
    /// than the budget stops at it: no wrap, no second row.
    pub(crate) fn row_text(&self, budget: usize) -> Option<String> {
        let slots = self.present_slots();
        let present = usize::from(slots.agent.is_some())
            + usize::from(slots.model.is_some())
            + usize::from(slots.stamp.is_some());
        let fixed_width = slots.agent.map_or(0, UnicodeWidthStr::width)
            + slots.stamp.as_deref().map_or(0, UnicodeWidthStr::width);
        let separators = present.saturating_sub(1) * UnicodeWidthStr::width(FOOTER_SEPARATOR);
        let flexible = budget.saturating_sub(fixed_width + separators);

        let model_display = slots
            .model
            .map(|model| front_truncate_slug(model, flexible))
            .filter(|display| !display.is_empty());
        let segments = slots.segments(model_display.as_deref());
        if segments.is_empty() {
            return None;
        }

        let text = clip_to_budget(&segments.join(FOOTER_SEPARATOR), budget);
        let pad = budget.saturating_sub(UnicodeWidthStr::width(text.as_str()));
        Some(format!("{}{text}", " ".repeat(pad)))
    }

    /// The slots that render, in the ruled order: agent, model, stamp.
    ///
    /// A slot holding an empty or whitespace identity is unknown, not a segment
    /// with no word in it, so it is skipped like an absent one: the composition
    /// never opens with a separator.
    fn present_slots(&self) -> FooterSlots<'_> {
        FooterSlots {
            agent: self
                .agent
                .as_deref()
                .filter(|agent| !agent.trim().is_empty()),
            model: self
                .model
                .as_deref()
                .filter(|model| !model.trim().is_empty()),
            stamp: self.timestamp_millis.and_then(stamp_text),
        }
    }
}

/// The footer's present slots: each fact that renders, carried verbatim.
struct FooterSlots<'a> {
    agent: Option<&'a str>,
    model: Option<&'a str>,
    stamp: Option<String>,
}

impl FooterSlots<'_> {
    /// The present slots' segments in the ruled order, with the model's segment
    /// supplied by the caller: the agent and the stamp hold their fact verbatim.
    fn segments<'b>(&'b self, model: Option<&'b str>) -> Vec<&'b str> {
        let mut segments = Vec::with_capacity(3);
        segments.extend(self.agent);
        segments.extend(model);
        segments.extend(self.stamp.as_deref());
        segments
    }
}

// endregion: --- FooterFacts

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

    /// The summary this entry's call row carries after the tool's identity: the
    /// entry's own timing line when it derives one, and the call's drawn line
    /// otherwise.
    ///
    /// The entry owns the timing line because it is the one holder that knows the
    /// producer's measure. A surface composing the summary itself would read the
    /// bound where the measure is known — the same record drawing one row on one
    /// surface and another row on the next — which is the drift this source
    /// closes. One source, one row.
    fn call_summary(&self) -> String {
        self.nu_summary().unwrap_or_else(|| self.call.call_line())
    }

    /// The measure tail this entry's row carries: `⏱ {formatted}` when the
    /// producer settled the call with a measure and the call is not a `nu`
    /// call — that rail's own summary already carries the measure or the bound.
    fn measure_tail(&self) -> Option<String> {
        if self.call.kind() == ToolKind::Builtin(BuiltinKind::Nu) {
            return None;
        }
        Some(format!(" ⏱ {}", Self::format_elapsed(self.elapsed_millis?)))
    }

    /// The `nu` rail's summary: the time the command took, or the bound it was
    /// given.
    ///
    /// The elapsed is a settle-time fact: a call that carries a measure prints it
    /// alone, and one that carries none — the call still running, or a replayed
    /// session, which keeps no timing — prints the bound it was given. Nothing is
    /// derived while the call runs.
    ///
    /// `None` when the entry is not a `nu` call that names a command: that rail
    /// has no timing line to draw, so its row keeps the drawer's own summary.
    pub(crate) fn nu_summary(&self) -> Option<String> {
        if self.call.kind() != ToolKind::Builtin(BuiltinKind::Nu) {
            return None;
        }
        let bound = self.call.nu_bound()?;
        Some(match self.elapsed_millis {
            Some(elapsed) => format!("⏱ {}", Self::format_elapsed(elapsed)),
            None => format!("⏱ {bound}s"),
        })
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

/// The separator between two footer segments.
const FOOTER_SEPARATOR: &str = " · ";

/// How a footer stamp reads: the local wall clock, minute resolution.
const STAMP_FORMAT: &str = "%Y-%m-%d %H:%M";

/// The stamp a footer shows for `millis`: the local wall clock at minute
/// resolution, or `None` when the value is not a representable instant.
fn stamp_text(millis: i64) -> Option<String> {
    let stamp = DateTime::from_timestamp_millis(millis)?;
    Some(stamp.with_timezone(&Local).format(STAMP_FORMAT).to_string())
}

/// `text` cut to at most `budget` display columns, on a character boundary: a
/// footer never wraps and never spills past the budget it is given.
fn clip_to_budget(text: &str, budget: usize) -> String {
    if UnicodeWidthStr::width(text) <= budget {
        return text.to_string();
    }
    let mut clipped = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + width > budget {
            break;
        }
        used += width;
        clipped.push(ch);
    }
    clipped
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/transcript/entry.rs"]
mod entry_test;

#[cfg(test)]
#[path = "../../test/transcript/footer.rs"]
mod footer_test;

// endregion: --- Tests

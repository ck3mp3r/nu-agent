//! The prose entry's footer: the facts it shows and how they compose.

use chrono::{DateTime, Local};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::message::MessageEntry;
use crate::footer::front_truncate_slug;
use crate::transcript::ir::MessageRole;

// region:    --- Types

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

/// The separator between two footer segments.
const FOOTER_SEPARATOR: &str = " · ";

/// How a footer stamp reads: the local wall clock, minute resolution.
const STAMP_FORMAT: &str = "%Y-%m-%d %H:%M";

/// The stamp a footer shows for `millis`: the local wall clock at minute
/// resolution, or `None` when the value is not a representable instant.
pub(super) fn stamp_text(millis: i64) -> Option<String> {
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

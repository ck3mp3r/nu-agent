//! The footer's one-liner: the facts it is composed from, and the segments both
//! surfaces draw from those facts.
//!
//! The composition is the shared vocabulary: which segments the left end carries
//! and in what order, how each is budgeted and cut, and the exact bytes of the
//! usage tail and the right end. A surface styles the segments and places them;
//! it never decides what they say.

// region:    --- Modules

mod cut;

use cut::{
    compact_token_count, cut_segments, cut_segments_from_front, display_width, dollars_label,
    joined, separator, tail_ellipsize,
};

pub(crate) use cut::front_truncate_slug;

// endregion: --- Modules

use std::borrow::Cow;
use std::path::Path;

use unicode_width::UnicodeWidthStr;

// region:    --- Types

/// The busy spinner's own cadence: one glyph step every 150 ms.
pub const SPINNER_CADENCE_MS: u128 = 150;

/// The columns the working path's label is allowed before the footer's own cut.
const PWD_BUDGET: usize = 40;

/// The busy spinner's frames, one per cadence step.
const BUSY_SPINNER_FRAMES: &[&str] = &["◐", "◓", "◑", "◒"];

/// The glyph a session that runs nothing draws.
const IDLE_INDICATOR: &str = "○";

/// The glyph in front of the branch label.
const BRANCH_GLYPH: char = '\u{e725}';

/// The separator between two footer segments.
const SEPARATOR: &str = " ┃ ";

/// The columns one separator spends.
const SEPARATOR_WIDTH: usize = 3;

/// The columns the indicator and the space after it spend.
const INDICATOR_WIDTH: usize = 2;

/// The width of the model segment kept clear while the agent's budget is
/// derived.
const MIN_MODEL_WIDTH: usize = 1;

/// The smallest gap the two ends of the footer keep between them.
const ENDS_GAP: usize = 1;

/// What one footer segment is: the role that selects its style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FooterPart {
    Indicator,
    Agent,
    Separator,
    Model,
    Usage,
    Branch,
    Cwd,
    /// The gap that pushes the right end to the row's edge: a placement, not a
    /// fact, so it paints nothing.
    Gap,
}

/// One footer segment: its role and the exact text the footer draws for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterSegment {
    pub part: FooterPart,
    pub text: String,
}

/// A session's money as the footer prints it: the total, and whether some call
/// was not fully priced so the total is a lower bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CostTotal {
    pub total: f64,
    pub lower_bound: bool,
}

/// The usage tail's facts: the newest call's counters and what the session cost.
///
/// Absent stays absent: a call that reported no reasoning count reports none, and
/// a session nothing priced carries no cost.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UsageFacts {
    pub latest_total: u64,
    pub window_max: Option<u64>,
    pub reasoning: Option<u64>,
    pub cost: Option<CostTotal>,
}

/// The footer's facts: who the session runs as, what it has spent, and where it
/// works.
#[derive(Debug, Clone, PartialEq)]
pub struct FooterFacts<'a> {
    /// The clock reading a busy session's indicator animates at. `None` is the
    /// idle indicator.
    pub busy_millis: Option<u128>,
    /// The agent's label: the persona's identity, with the icon the caller pairs
    /// it with already in it.
    pub agent: Option<Cow<'a, str>>,
    pub model: &'a str,
    /// The usage tail's facts. A surface that draws the left end always fills it: a call
    /// that has not settled yet reports a total of zero, which is the `0` the TUI's footer
    /// paints too. One that composes the right end alone leaves it `None`.
    pub usage: Option<UsageFacts>,
    pub branch: Option<&'a str>,
    /// The working path's label, already abbreviated by [`format_pwd`].
    pub cwd: Option<&'a str>,
}

// endregion: --- Types

// region:    --- FooterFacts

impl FooterFacts<'_> {
    /// The left end: the indicator, then the pair the session runs as, then what
    /// its calls have spent, each pair joined by one separator.
    ///
    /// The usage tail is budgeted first so it survives, the agent's budget is
    /// derived next, and the model takes the flexible remainder: an absent fact
    /// draws no segment, never a placeholder.
    pub fn left(&self, available_width: usize) -> Vec<FooterSegment> {
        let budget = available_width.saturating_sub(INDICATOR_WIDTH);
        let usage_text = self.usage.map(|usage| usage.text()).unwrap_or_default();
        let token_segment_width = if usage_text.is_empty() {
            0
        } else {
            SEPARATOR_WIDTH + UnicodeWidthStr::width(usage_text.as_str())
        };
        let after_tokens = budget.saturating_sub(token_segment_width);

        let agent_label = self.agent.as_deref().filter(|agent| !agent.is_empty());
        let agent_display = agent_label.map(|agent| {
            let agent_budget = after_tokens.saturating_sub(SEPARATOR_WIDTH + MIN_MODEL_WIDTH);
            tail_ellipsize(agent, agent_budget)
        });
        let model_budget = match &agent_display {
            Some(agent) => after_tokens
                .saturating_sub(UnicodeWidthStr::width(agent.as_str()) + SEPARATOR_WIDTH),
            None => after_tokens,
        };
        let model_display = tail_ellipsize(self.model, model_budget);

        let mut segments = Vec::with_capacity(6);
        segments.push(FooterSegment {
            part: FooterPart::Indicator,
            text: format!("{} ", status_indicator(self.busy_millis)),
        });
        if let Some(agent) = agent_display {
            segments.push(FooterSegment {
                part: FooterPart::Agent,
                text: agent,
            });
            segments.push(separator());
        }
        segments.push(FooterSegment {
            part: FooterPart::Model,
            text: model_display,
        });
        if !usage_text.is_empty() {
            segments.push(separator());
            segments.push(FooterSegment {
                part: FooterPart::Usage,
                text: usage_text,
            });
        }
        segments
    }

    /// The right end: the branch the session works on, then the path it works in.
    pub fn right(&self) -> Vec<FooterSegment> {
        let branch = self.branch_segment();
        let cwd = self.cwd_segment();
        let mut segments = Vec::with_capacity(3);
        if let Some(branch) = &branch {
            segments.push(branch.clone());
        }
        if let Some(cwd) = cwd {
            if !segments.is_empty() {
                segments.push(separator());
            }
            segments.push(cwd);
        }
        segments
    }

    /// The footer's rows at `width`: the one row both ends fit in, and the right end
    /// right-aligned on the row under it when they do not.
    ///
    /// The width is spent in the footer's priority order: the identity pair holds,
    /// then the usage tail, then the branch, then the path. So the left end is cut
    /// from its tail — which is the usage segment — and never for the right end's
    /// sake: when the two ends do not fit beside each other the left takes the whole
    /// width and the right end moves to its own row. A right end wider than the width
    /// itself is cut from its front, so the ink that survives stands where the right
    /// alignment puts it.
    ///
    /// The gap between the ends on a single row is a segment of its own, so a surface
    /// that styles segments has a span for every byte of the row.
    pub fn rows(&self, width: usize) -> (Vec<FooterSegment>, Option<Vec<FooterSegment>>) {
        let left = cut_segments(self.left(width), width);
        let right = self.right();
        if right.is_empty() {
            return (left, None);
        }
        let left_width = display_width(&joined(&left));
        let mut row = left;
        let right_width = display_width(&joined(&right));
        if left_width + ENDS_GAP + right_width <= width {
            row.push(FooterSegment {
                part: FooterPart::Gap,
                text: " ".repeat(width - left_width - right_width),
            });
            row.extend(right);
            return (row, None);
        }
        (row, Some(cut_segments_from_front(right, width)))
    }
}

impl FooterFacts<'_> {
    /// The branch segment, when the session reported a branch.
    fn branch_segment(&self) -> Option<FooterSegment> {
        self.branch
            .filter(|branch| !branch.is_empty())
            .map(|branch| FooterSegment {
                part: FooterPart::Branch,
                text: format!("{BRANCH_GLYPH} {branch}"),
            })
    }

    /// The working path's segment, cut to its budget from the tail: a working
    /// path is named by its leaf.
    fn cwd_segment(&self) -> Option<FooterSegment> {
        self.cwd
            .filter(|cwd| !cwd.is_empty())
            .map(|cwd| FooterSegment {
                part: FooterPart::Cwd,
                text: tail_ellipsize(cwd, PWD_BUDGET),
            })
    }
}

// endregion: --- FooterFacts

// region:    --- UsageFacts

impl UsageFacts {
    /// The usage tail as one run of text: the newest total, the share of the
    /// window it fills when the window is known, the reasoning count the call
    /// reported, and what the session cost.
    pub fn text(&self) -> String {
        let tokens = match self.window_max.filter(|max| *max > 0) {
            Some(max) => {
                let pct =
                    ((self.latest_total as u128).saturating_mul(100) / (max as u128)).min(100);
                format!("{} ({pct}%)", compact_token_count(self.latest_total))
            }
            None => compact_token_count(self.latest_total),
        };
        let mut segments = vec![tokens];
        if let Some(reasoning) = self.reasoning {
            segments.push(format!("{reasoning} thinking"));
        }
        if let Some(cost) = self.cost {
            segments.push(cost_label(cost.total, cost.lower_bound));
        }
        segments.join(" · ")
    }
}

// endregion: --- UsageFacts

// region:    --- Functions

/// The footer's indicator glyph at a clock reading: a frame of the busy spinner
/// while a turn runs, and the idle indicator when nothing does.
pub fn status_indicator(now_millis: Option<u128>) -> &'static str {
    match now_millis {
        Some(ms) => {
            let idx = ((ms / SPINNER_CADENCE_MS) % BUSY_SPINNER_FRAMES.len() as u128) as usize;
            BUSY_SPINNER_FRAMES[idx]
        }
        None => IDLE_INDICATOR,
    }
}

/// The working path's label: the path with the user's home abbreviated to `~`.
///
/// The home is the caller's to read — a boundary fact, never this layer's.
pub fn format_pwd(cwd: &Path, home: Option<&str>) -> String {
    let path = cwd.to_string_lossy();
    match home.and_then(|home| path.strip_prefix(home)) {
        Some(rest) => format!("~{rest}"),
        None => path.into_owned(),
    }
}

/// A cost in USD: tenths of a cent below a dollar, cents above, marked a lower
/// bound when some call was not fully priced.
pub fn cost_label(total: f64, lower_bound: bool) -> String {
    let more = if lower_bound { "+" } else { "" };
    format!("{}{more}", dollars_label(total))
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/footer/test.rs"]
mod test;

// endregion: --- Tests

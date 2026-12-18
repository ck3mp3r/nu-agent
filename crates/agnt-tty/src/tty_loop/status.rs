//! The status row's facts, as data.
//!
//! The render-stats band's counters are derived from the same record, so the two
//! rows a user reads at the screen's bottom are one set of facts drawn twice.
//!
//! The mode holds the runtime, so it is the one end that knows which model and
//! which persona are active when the session opens, where it runs, and which
//! window the model was resolved with; the loop learns every later change from the
//! switch reports the same mode sends back. What the session's calls spent is the
//! loop's own: it folds one entry per call out of the turns it hosts. The transient
//! line above the footer is the loop's own too, and it is a note plus the stamp its
//! window is measured from, never a sentence: the words a message says are the
//! drawer's. A warning is the exception the rule does not bend for: the words are the
//! runtime's narration, which the note carries as the data it is. Nothing here is
//! drawn: the record carries the facts, and the view derives the row a user reads
//! from them.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use agnt_kernel::{ActiveModel, PromptStamps, Usage};
use agnt_render::footer::{CostTotal, FooterFacts, UsageFacts};
use agnt_runtime::llm::{SessionCost, SessionCostTotal};

use super::report::SwitchReport;

// region:    --- Types

/// What a submission waits for: the running turn, before the apply lands.
///
/// The three the documentation defers (:952) — `/new`, a model switch, and an agent
/// switch — are named here once, so the note the status line carries and the window
/// it lives for are decided by the same enumerated answer. Each one's apply would
/// otherwise move the session out from under a turn the loop still hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Deferred {
    /// `/new`: the session the arriving turn would run in does not exist yet.
    New,
    /// A model switch: the turn in flight resolved its model already.
    Model,
    /// An agent switch: the running turn runs as the persona it opened with.
    Agent,
}

/// What a transient line above the footer says.
///
/// The note is the fact and the sentence is the drawer's, so no note of the loop's
/// own carries wording. The kind the note belongs to decides how long it lives: an
/// armed or finished confirmation and a deferred apply are neutral lines that expire
/// on their window, a warning is the runtime's own text on a longer one, and a stop
/// marker is a notice that outlives its turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StatusNote {
    /// The first `Esc` armed the cancel: a press inside this note's window is the
    /// one that confirms it.
    CancelArmed,
    /// A press found the turn already settled: nothing was left to cancel.
    TurnFinished,
    /// A submission the running turn holds back: it applies at that turn's finish.
    Deferred(Deferred),
    /// The runtime narrated a warning.
    ///
    /// A warning is transient footer state and never a transcript row: the words are
    /// the narration's, because the runtime is the one end that knows them, and no
    /// producer persists a warning — so a resumed session replays none.
    Warning(String),
    /// The turn was asked to stop.
    TurnStopped,
}

/// A transient line, with the stamp and the window its kind lives for.
///
/// The window is held beside the stamp rather than looked up by kind at every read,
/// because a window only a const can express is one no test can expire without
/// sleeping the seconds it lives for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusMessage {
    note: StatusNote,
    written_at: Instant,
    /// The window this line lives for, or `None` for a marker only its own turn
    /// retires.
    window: Option<Duration>,
}

/// The newest call's usage, as the footer's tail draws it.
///
/// Absent stays absent: a call that reported no reasoning count reports none, and
/// a wire that omitted the total leaves the count the call before it reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UsageTail {
    latest_total: u64,
    reasoning: Option<u64>,
}

/// The counters the render-stats band reports, as data.
///
/// The band is the loop's own instrument, so its counters are the ones the loop
/// holds: what its newest call reported, the window the session's model was
/// resolved with, what every call it hosted cost, and the two counts it keeps
/// beside the session's facts. Nothing here is drawn: every word around a counter
/// is the drawer's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StatsBand {
    /// The newest call's total tokens, or `None` before any call reported one.
    pub(crate) tokens: Option<u64>,
    /// The context window the session's model was resolved with.
    pub(crate) window: Option<u64>,
    /// What the loop's calls cost, or `None` when nothing was priced.
    pub(crate) cost: Option<CostTotal>,
    /// How many prompts wait behind the running turn.
    pub(crate) queued: usize,
    /// How many entries the running turn's fold is still growing.
    pub(crate) live: usize,
}

/// What the footer says about the session: who it runs as, where it runs, and what
/// its calls have spent.
///
/// An empty record is the state before the mode handed any fact, and the view draws
/// no row for it: a footer naming nothing is worse than none.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LoopStatus {
    /// The model the session runs as, with the reasoning level its spec selected:
    /// the bare identity the picker's rows are keyed on, and the level beside it.
    active_model: ActiveModel,
    agent: Option<String>,
    /// The icon the active persona names, as the mode read it: the footer pairs it
    /// with the agent's identity, and the `/status` panel names the identity bare.
    persona_icon: Option<String>,
    /// The working path as the mode labelled it, with the user's home abbreviated.
    cwd_label: Option<String>,
    /// The branch the repository's HEAD names, as data.
    branch: Option<String>,
    /// The context window the session's model was resolved with, when the runtime
    /// knows one.
    context_window_max: Option<u64>,
    /// The newest call's usage, or `None` before any call settled.
    usage: Option<UsageTail>,
    /// What every call this loop hosted cost, in the runtime's own accumulator.
    session_cost: SessionCost,
}

// endregion: --- Types

// region:    --- Constructors

impl LoopStatus {
    /// The identity a session opens as: the model it resolved and the persona
    /// loaded beside it.
    pub fn new(model: impl Into<String>, agent: Option<String>) -> Self {
        Self {
            active_model: ActiveModel::new(model),
            agent,
            ..Self::default()
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl StatusNote {
    /// Whether this line is the turn's own report, and leaves with it.
    ///
    /// A neutral line is about the turn that is now over — the arm it confirmed, the
    /// notice it owed, the apply it held back — so it goes with the settle. A warning
    /// is the runtime's report on a session, and the stop marker outlives the turn it
    /// stopped; both stay until their own window or the next turn start takes them.
    pub(crate) fn leaves_with_the_turn(&self) -> bool {
        matches!(
            self,
            Self::CancelArmed | Self::TurnFinished | Self::Deferred(_)
        )
    }
}

impl StatusMessage {
    /// `note`, stamped now, living for `window`: the press that writes a message
    /// starts the window its kind keeps.
    pub(crate) fn new(note: StatusNote, window: Option<Duration>) -> Self {
        Self {
            note,
            written_at: Instant::now(),
            window,
        }
    }

    pub(crate) fn note(&self) -> &StatusNote {
        &self.note
    }

    /// Whether the message's window ran out at `now`. A note that keeps no window —
    /// the stop marker — never expires on the clock: only the next turn start (or a
    /// session switch) takes it away.
    pub(crate) fn expired(&self, now: Instant) -> bool {
        self.window
            .is_some_and(|window| now.saturating_duration_since(self.written_at) >= window)
    }
}

// endregion: --- Methods

// region:    --- Chainable Setters

impl LoopStatus {
    /// The facts about where the session runs: the working path as the mode
    /// labelled it, and the branch its repository's HEAD names.
    pub fn with_location(mut self, cwd_label: Option<String>, branch: Option<String>) -> Self {
        self.cwd_label = cwd_label;
        self.branch = branch;
        self
    }

    /// The context window the session's model was resolved with.
    pub fn with_context_window(mut self, max_tokens: Option<u64>) -> Self {
        self.context_window_max = max_tokens;
        self
    }

    /// The reasoning level the session's model was resolved with: the level the
    /// switch a model row confirms carries, when its spec named one.
    pub fn with_reasoning_level(mut self, level: Option<String>) -> Self {
        self.active_model.level = level;
        self
    }

    /// The icon the active persona names, when it names one: the footer draws it
    /// beside the agent's identity, as the TUI does.
    pub fn with_persona_icon(mut self, icon: Option<String>) -> Self {
        self.persona_icon = icon;
        self
    }
}

// endregion: --- Chainable Setters

// region:    --- Methods

impl LoopStatus {
    /// Fold a report of the facts the session runs as onto the ones this loop
    /// holds.
    ///
    /// The spend stays: it is what this loop recorded from the turns it hosted,
    /// and a report names who runs and where, never what the session cost.
    pub(crate) fn adopt(&mut self, report: LoopStatus) {
        self.active_model = report.active_model;
        self.agent = report.agent;
        self.persona_icon = report.persona_icon;
        self.cwd_label = report.cwd_label;
        self.branch = report.branch;
        self.context_window_max = report.context_window_max;
    }

    /// Record what one call reported: its tokens, and what it cost.
    ///
    /// One fold per call is the accounting rule the TUI keeps: the tail carries the
    /// newest call's counters, and the accumulator adds that call's money.
    pub(crate) fn fold_usage(&mut self, usage: &Usage) {
        let latest_total = usage
            .total_tokens
            .or_else(|| self.usage.as_ref().map(UsageTail::latest_total))
            .unwrap_or(0);
        self.usage = Some(UsageTail {
            latest_total,
            reasoning: usage.reasoning_tokens,
        });
        self.session_cost.record(usage.cost, usage.cost_complete);
    }

    /// Fold a switch the mode applied onto the fact it moved.
    ///
    /// A switch that applied nothing leaves every fact as it was: the reason it
    /// failed is a transcript row, not a footer, and a footer that changed to name
    /// a failure would report a session that is not the one running. A theme is
    /// the surface's ink and not a session fact, so it moves nothing here.
    pub(crate) fn fold_report(&mut self, report: &SwitchReport) {
        match report {
            SwitchReport::Model(Ok(status)) | SwitchReport::Agent(Ok(status)) => {
                self.adopt(status.clone());
            }
            SwitchReport::Session(Ok(attached)) => self.adopt(attached.status().clone()),
            SwitchReport::Model(Err(_))
            | SwitchReport::Agent(Err(_))
            | SwitchReport::Session(Err(_))
            | SwitchReport::Theme(_) => {}
        }
    }
}

// endregion: --- Methods

// region:    --- Accessors

impl LoopStatus {
    /// The identity the rows state: the model, with the level it selected.
    pub(crate) fn identity(&self) -> String {
        self.active_model.identity()
    }

    /// The model the session runs as, bare: the identity a picker row is keyed on,
    /// with the level a switch selected beside it and never inside it.
    pub(crate) fn active_model(&self) -> &ActiveModel {
        &self.active_model
    }

    /// What the newest call reported as its total, or `None` before any call
    /// settled: the count a row's availability is measured against.
    pub(crate) fn consumed_tokens(&self) -> Option<u64> {
        self.usage.as_ref().map(UsageTail::latest_total)
    }

    pub(crate) fn agent(&self) -> Option<&str> {
        self.agent.as_deref()
    }
}

impl UsageTail {
    pub(crate) fn latest_total(&self) -> u64 {
        self.latest_total
    }
}

// endregion: --- Accessors

// region:    --- Band

impl LoopStatus {
    /// The counters the band reports: what the session's facts say, and the two
    /// counts the loop keeps beside them.
    pub(crate) fn band(&self, queued: usize, live: usize) -> StatsBand {
        StatsBand {
            tokens: self.usage.as_ref().map(UsageTail::latest_total),
            window: self.context_window_max,
            cost: self.cost_total(),
            queued,
            live,
        }
    }
}

// endregion: --- Band

// region:    --- Prompt

impl LoopStatus {
    /// The footer facts a prompt this session accepts carries: the identity pair
    /// the session runs as, and no stamp.
    ///
    /// The pair is the data the loop holds; how it reads is the drawer's. A fact
    /// the session does not hold stays absent, so a surface that has learned no
    /// identity stamps none — the composition skips an absent identity exactly as
    /// it skips an empty one.
    ///
    /// The stamp slot stays absent: a prompt's instant is the record's fact,
    /// published by the boundary that accepted it. A reading taken here would be
    /// a surface-side clock, and it would drift on every repaint of the queue.
    pub(crate) fn stamps(&self) -> PromptStamps {
        let identity = self.identity();
        PromptStamps {
            millis: None,
            model: (!identity.trim().is_empty()).then_some(identity),
            agent: self.agent.clone().filter(|agent| !agent.trim().is_empty()),
        }
    }
}

// endregion: --- Prompt

// region:    --- Footer

impl LoopStatus {
    /// The footer's facts, as the shared footer model reads them.
    ///
    /// `busy_millis` is the clock reading a running turn's indicator animates at, read
    /// by the host that paints: this surface repaints on messages, and the host's tick
    /// is the message that carries the reading here while a turn owns the line. `None`
    /// is the idle indicator.
    ///
    /// The tail is always drawn: a call that has not settled yet reports a total of
    /// zero, which is what the TUI's footer paints, so a session that has spent nothing
    /// reads `0` rather than losing its tail. `model` is the identity the row states:
    /// the pair this record holds is the data, and its spelling is the drawer's —
    /// handed in because the footer borrows it.
    pub(crate) fn footer<'a>(
        &'a self,
        busy_millis: Option<u128>,
        model: &'a str,
    ) -> FooterFacts<'a> {
        FooterFacts {
            busy_millis,
            agent: self.agent_label(),
            model,
            usage: Some(UsageFacts {
                latest_total: self.usage.as_ref().map_or(0, UsageTail::latest_total),
                window_max: self.context_window_max,
                reasoning: self.usage.as_ref().and_then(|tail| tail.reasoning),
                cost: self.cost_total(),
            }),
            branch: self.branch.as_deref(),
            cwd: self.cwd_label.as_deref(),
        }
    }

    /// The agent's footer label: the persona's identity with the icon it names, as the
    /// TUI's own footer composes it.
    ///
    /// The pair is joined here, at the facts boundary, because the footer's datum is the
    /// label a user reads: the view places the segment and never composes its words.
    fn agent_label(&self) -> Option<Cow<'_, str>> {
        let agent = self.agent.as_deref()?;
        match &self.persona_icon {
            Some(icon) => Some(Cow::Owned(format!("{agent} {icon}"))),
            None => Some(Cow::Borrowed(agent)),
        }
    }

    /// What the session's calls cost, as the footer's money datum.
    fn cost_total(&self) -> Option<CostTotal> {
        match self.session_cost.total() {
            SessionCostTotal::Unpriced => None,
            SessionCostTotal::Priced { total, lower_bound } => {
                Some(CostTotal { total, lower_bound })
            }
        }
    }
}

// endregion: --- Footer

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/tty_loop/status.rs"]
mod status_test;

// endregion: --- Tests

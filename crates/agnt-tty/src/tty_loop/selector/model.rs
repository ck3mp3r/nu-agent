//! The selector model: the pool a picker draws, the query, and the highlight.
//!
//! The model owns only the choosing — the query text, the highlighted row, and the rows
//! the query leaves — while the kind names which pool it draws and what a confirmed row
//! means. The block a view paints is derived from the rows: their sections come from the
//! render layer's walk, so the two surfaces cannot drift on where a head sits.

use agnt_render::catalog::picker::{
    AGENT_EMPTY_STATE, LEVEL_EMPTY_STATE, MODEL_EMPTY_STATE, SESSION_EMPTY_STATE,
    THEME_EMPTY_STATE, THEME_HINT,
};
use agnt_render::catalog::{SectionedRows, SessionDay, sectioned};

use super::facts::SelectorOption;

// region:    --- Types

/// The pool a selector draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorKind {
    /// The host's slash commands: the pool `/` opens and the draft's text narrows.
    Palette,
    /// The launcher's action rows: the panels and pickers this surface opens, which
    /// `Ctrl-P` names and `/` does not.
    Launcher,
    /// The model catalog the config resolved.
    Model,
    /// One model's listed reasoning levels: the model picker's second step.
    ModelLevel,
    /// The persona catalog.
    Agent,
    /// The session catalog.
    Session,
    /// The theme pool the render layer lists.
    Theme,
}

/// The pool a chosen row opens.
///
/// The two shapes are the two ways a pool comes into being: the loop builds it
/// from the catalog it holds, or the row carries it — the model's own levels,
/// read when the model catalog was built.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SelectorStep {
    /// A pool the loop builds from its catalogs.
    Catalog(SelectorKind),
    /// The pool the row carries.
    Carried {
        kind: SelectorKind,
        options: Vec<SelectorOption>,
    },
}

/// The open selector.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SelectorModel {
    kind: SelectorKind,
    query: String,
    options: Vec<SelectorOption>,
    /// The highlighted row, as an index into the filtered rows.
    index: usize,
    /// The selector this one replaced: the pool a second step was opened from.
    /// `Esc` restores it, so the row a press took is still highlighted.
    back: Option<Box<SelectorModel>>,
}

// endregion: --- Types

// region:    --- Constructors

impl SelectorKind {
    /// What the block says when this pool holds no row at all: each picker names
    /// its own reason, because a picker with no data is not an empty list.
    pub(crate) fn empty_state(self) -> Option<&'static str> {
        match self {
            Self::Palette | Self::Launcher => None,
            Self::Model => Some(MODEL_EMPTY_STATE),
            Self::ModelLevel => Some(LEVEL_EMPTY_STATE),
            Self::Agent => Some(AGENT_EMPTY_STATE),
            Self::Session => Some(SESSION_EMPTY_STATE),
            Self::Theme => Some(THEME_EMPTY_STATE),
        }
    }

    /// The sentence this picker shows above its table in place of a query line, or
    /// `None` for a picker whose row is the query the user typed.
    pub(crate) fn hint(self) -> Option<&'static str> {
        match self {
            Self::Theme => Some(THEME_HINT),
            Self::Palette
            | Self::Launcher
            | Self::Model
            | Self::ModelLevel
            | Self::Agent
            | Self::Session => None,
        }
    }

    /// Whether this pool's query is the composer's draft.
    ///
    /// The `/`-palette is the one pool the draft drives: its trigger opens it, its query
    /// is the text behind the slash, and closing it drops that draft with the query. Every
    /// other picker owns its query, so the draft it was opened over stays where it is and
    /// returns untouched when the block closes.
    pub(crate) fn drives_draft(self) -> bool {
        matches!(self, Self::Palette)
    }
}

impl SelectorModel {
    /// A selector over `options`, with an empty query.
    pub(crate) fn new(kind: SelectorKind, options: Vec<SelectorOption>) -> Self {
        Self {
            kind,
            query: String::new(),
            options,
            index: 0,
            back: None,
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl SelectorModel {
    /// Move the highlight one row up, clamped at the first row.
    pub(crate) fn move_up(&mut self) {
        self.index = self.index.saturating_sub(1);
    }

    /// Move the highlight one row down, clamped at the last row.
    pub(crate) fn move_down(&mut self) {
        let len = self.filtered().len();
        if len == 0 {
            self.index = 0;
            return;
        }
        self.index = (self.index + 1).min(len - 1);
    }

    /// Set the query outright: the palette derives it from the draft.
    pub(crate) fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.clamp();
    }

    /// Append typed text to the query: a picker the composer does not drive.
    pub(crate) fn push_query(&mut self, text: &str) {
        self.query.push_str(text);
        self.clamp();
    }

    /// Drop the query's last character.
    pub(crate) fn pop_query_char(&mut self) {
        self.query.pop();
        self.clamp();
    }

    /// Replace the pool: the model picker's second step opens over the row's own
    /// levels, with an empty query on its first row. The pool it replaced is kept
    /// behind it, so a press of `Esc` returns to the row this one was opened from.
    pub(crate) fn restart(&mut self, kind: SelectorKind, options: Vec<SelectorOption>) {
        let back = core::mem::replace(self, Self::new(kind, options));
        self.back = Some(Box::new(back));
    }

    /// Step back to the pool this one was opened from, answering whether there was
    /// one: the row the step was taken from is still highlighted, because the whole
    /// selector it belonged to comes back.
    pub(crate) fn step_back(&mut self) -> bool {
        match self.back.take() {
            Some(back) => {
                *self = *back;
                true
            }
            None => false,
        }
    }

    /// The row the highlight covers, when any row survives the query.
    pub(crate) fn chosen(&self) -> Option<&SelectorOption> {
        self.filtered().get(self.index).copied()
    }
}

// endregion: --- Methods

// region:    --- Accessors

impl SelectorModel {
    pub(crate) fn kind(&self) -> SelectorKind {
        self.kind
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    /// The rows the query leaves, in the pool's order.
    pub(crate) fn filtered(&self) -> Vec<&SelectorOption> {
        self.options
            .iter()
            .filter(|option| fuzzy_matches(&self.query, &option.search_text()))
            .collect()
    }

    /// The rows the block paints, in the pool's order, with the index the highlight
    /// covers among them.
    ///
    /// The heads come from the render layer's section walk: one opens every
    /// contiguous run of one section key over the rows the query leaves, so a section
    /// whose rows the query filtered out loses its head with them, and no head is ever
    /// stored as a row. `today` is the clock reading a session's day head is labelled
    /// against. The walk's index counts the heads before it, so the highlight lands on
    /// the option it names.
    pub(crate) fn block(&self, today: SessionDay) -> SectionedRows<&SelectorOption> {
        let options = self.filtered();
        sectioned(
            &options,
            self.index,
            |option| option.section_key(),
            |option| option.head(today),
            |option| *option,
        )
    }
}

// endregion: --- Accessors

// region:    --- Support

impl SelectorModel {
    /// Keep the highlight on a row the query still leaves.
    fn clamp(&mut self) {
        let len = self.filtered().len();
        if len == 0 {
            self.index = 0;
        } else if self.index >= len {
            self.index = len - 1;
        }
    }
}

/// Whether `query` is a case-insensitive subsequence of `candidate`.
///
/// The contract the palette and every picker share: an empty query matches every
/// row, otherwise every character of the query must appear in the row in order,
/// with case folded.
pub(crate) fn fuzzy_matches(query: &str, candidate: &str) -> bool {
    let mut candidate_chars = candidate.chars().flat_map(char::to_lowercase);
    query
        .chars()
        .flat_map(char::to_lowercase)
        .all(|needle| candidate_chars.any(|hay| hay == needle))
}

// endregion: --- Support

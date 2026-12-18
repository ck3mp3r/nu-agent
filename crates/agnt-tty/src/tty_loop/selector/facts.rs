//! The rows a picker offers, and the facts each family's table draws.
//!
//! A row carries what a press writes back, the sentence the palette shows beside it,
//! and the facts its picker's table draws. The family is the classification: a model
//! row's cells are its identity, its window, its price and its two markers; a persona
//! row's are its name, its description and its active mark; a session row's are its day
//! and its title; and a theme's or a level's row is the one word its single column
//! draws.

use std::borrow::Cow;

use agnt_render::catalog::{SectionRow, SessionDay};
use agnt_runtime::protocol::picker::ModelPrice;

use super::model::{SelectorKind, SelectorStep};

// region:    --- Types

/// One row a selector offers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SelectorOption {
    /// What the row writes back when it is chosen.
    pub(crate) label: String,
    /// The sentence the palette shows beside its label. Every picker's row draws
    /// its table cells instead, because a pool's facts are data and not a sentence.
    pub(crate) summary: String,
    /// The facts the row's table cells draw, or `None` for a row of the palette:
    /// the columns are the pickers' alone.
    pub(crate) facts: Option<RowFacts>,
    /// What a chosen row opens instead of confirming: the picker's second step,
    /// or the pool a command launches.
    pub(crate) step: Option<SelectorStep>,
    /// The command line a launcher action serves, or `None` for a row that confirms
    /// with its own label. A launcher row draws the action's words and hands the
    /// command over, exactly as the slash row for the same action does.
    pub(crate) serves: Option<&'static str>,
}

/// The facts one row draws in its table, by the family it belongs to.
///
/// The family decides the table: a model row's cells are its identity, its window,
/// its price and its two markers; a persona row's are its name, its description and
/// its active mark; a session row's are its day and its title; and a theme's or a
/// level's row is the one word its single column draws.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RowFacts {
    /// A model row.
    Model(ModelRowFacts),
    /// A persona row.
    Agent(AgentRowFacts),
    /// A session row.
    Session(SessionRowFacts),
    /// A one-column row: the word the table's single column draws — a theme's
    /// display name, or a level's name.
    Cell(String),
}

/// The facts a model row draws beside its identity, as the TUI's columns carry
/// them.
///
/// The provider's friendly name is here and not in the row's label: it is the
/// section head the row opens, and a row that spelled it too would say it twice.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModelRowFacts {
    /// The provider block the row belongs to: its section's key.
    pub(crate) provider: String,
    /// The provider's friendly name: the section head the row opens.
    pub(crate) title: String,
    /// The context window the row's model was resolved with, in tokens.
    pub(crate) context_window: Option<u32>,
    /// What the row's model costs, or `None` when nothing prices it.
    pub(crate) cost: Option<ModelPrice>,
    /// Whether this configuration declares the model.
    pub(crate) configured: bool,
}

/// The facts a persona row draws beside its name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AgentRowFacts {
    /// The Description cell: what the persona says it does, or nothing when its
    /// front matter says nothing.
    pub(crate) description: String,
}

/// The facts a session row draws: the day it groups under and the title the store
/// holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SessionRowFacts {
    /// The day the row groups under, or `None` for a session whose record holds no
    /// instant — such a row carries no head and sorts after the rows that have one.
    pub(crate) day: Option<SessionDay>,
    /// The title the store holds, or `None` for a session it never titled. An
    /// untitled session draws an empty cell, never an invented label.
    pub(crate) title: Option<String>,
}

/// One row of a picker's block: a section head, or a row a press can take.
pub(crate) type SelectorRow<'a> = SectionRow<&'a SelectorOption>;

/// The key a row's section is grouped by: the provider block a model row opens, or
/// the day a session row falls on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SectionKey<'a> {
    Provider(&'a str),
    Day(SessionDay),
}

// endregion: --- Types

// region:    --- Constructors

impl SelectorOption {
    /// A row that confirms with `label`.
    pub(crate) fn row(label: impl Into<String>, summary: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            summary: summary.into(),
            facts: None,
            step: None,
            serves: None,
        }
    }

    /// A launcher row: the action's label and its sentence, and the command line the
    /// action serves when it is chosen.
    pub(crate) fn action(
        label: impl Into<String>,
        summary: impl Into<String>,
        serves: &'static str,
    ) -> Self {
        Self {
            label: label.into(),
            summary: summary.into(),
            facts: None,
            step: None,
            serves: Some(serves),
        }
    }

    /// A model row: the identity it confirms, the facts its table cells draw, and
    /// the level pool it carries — empty for a model that lists no level.
    pub(crate) fn model(
        label: impl Into<String>,
        facts: ModelRowFacts,
        levels: Vec<SelectorOption>,
    ) -> Self {
        let step = if levels.is_empty() {
            None
        } else {
            Some(SelectorStep::Carried {
                kind: SelectorKind::ModelLevel,
                options: levels,
            })
        };
        Self {
            label: label.into(),
            summary: String::new(),
            facts: Some(RowFacts::Model(facts)),
            step,
            serves: None,
        }
    }

    /// A persona row: the name it confirms, and the description its table draws
    /// beside it.
    pub(crate) fn agent(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            label: name.into(),
            summary: String::new(),
            facts: Some(RowFacts::Agent(AgentRowFacts {
                description: description.into(),
            })),
            step: None,
            serves: None,
        }
    }

    /// A session row: the id it confirms, the day it groups under, and the title the
    /// store holds.
    pub(crate) fn session(
        id: impl Into<String>,
        day: Option<SessionDay>,
        title: Option<String>,
    ) -> Self {
        Self {
            label: id.into(),
            summary: String::new(),
            facts: Some(RowFacts::Session(SessionRowFacts { day, title })),
            step: None,
            serves: None,
        }
    }

    /// A one-column row: the value it confirms and the word its column draws.
    pub(crate) fn cell(label: impl Into<String>, display: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            summary: String::new(),
            facts: Some(RowFacts::Cell(display.into())),
            step: None,
            serves: None,
        }
    }

    /// A row that opens the catalog pool `kind` instead of confirming.
    pub(crate) fn opening(
        label: impl Into<String>,
        summary: impl Into<String>,
        kind: SelectorKind,
    ) -> Self {
        Self {
            label: label.into(),
            summary: summary.into(),
            facts: None,
            step: Some(SelectorStep::Catalog(kind)),
            serves: None,
        }
    }
}

// endregion: --- Constructors

// region:    --- Support

impl SelectorOption {
    /// The line this row's press writes back: the command a launcher action serves, or
    /// the row's own label, which is the identity every picker's row confirms.
    pub(crate) fn submission(&self) -> &str {
        self.serves.unwrap_or(self.label.as_str())
    }

    /// The key the row's section is grouped by, or `None` for a family that paints a
    /// flat list.
    pub(super) fn section_key(&self) -> Option<SectionKey<'_>> {
        match &self.facts {
            Some(RowFacts::Model(facts)) => Some(SectionKey::Provider(facts.provider.as_str())),
            Some(RowFacts::Session(facts)) => facts.day.map(SectionKey::Day),
            Some(RowFacts::Agent(_) | RowFacts::Cell(_)) | None => None,
        }
    }

    /// The label the row's section head carries. A session's head is its day, read
    /// against the clock: today and yesterday by name, an earlier day by its date.
    /// A row that belongs to no section labels none.
    pub(super) fn head(&self, today: SessionDay) -> String {
        match &self.facts {
            Some(RowFacts::Model(facts)) => facts.title.clone(),
            Some(RowFacts::Session(facts)) => {
                facts.day.map(|day| day.label(today)).unwrap_or_default()
            }
            Some(RowFacts::Agent(_) | RowFacts::Cell(_)) | None => String::new(),
        }
    }

    /// The text the query matches: the row's label, plus the words a row is findable
    /// by and never draws — a model's provider and the provider's friendly name, a
    /// persona's description, a session's stored title, a theme's display name.
    pub(super) fn search_text(&self) -> Cow<'_, str> {
        match &self.facts {
            Some(RowFacts::Model(facts)) => {
                Cow::Owned(format!("{} {} {}", self.label, facts.provider, facts.title))
            }
            Some(RowFacts::Agent(facts)) => {
                Cow::Owned(format!("{} {}", self.label, facts.description))
            }
            Some(RowFacts::Session(facts)) => Cow::Owned(format!(
                "{} {}",
                self.label,
                facts.title.as_deref().unwrap_or_default()
            )),
            Some(RowFacts::Cell(display)) => Cow::Owned(format!("{} {display}", self.label)),
            None => Cow::Borrowed(self.label.as_str()),
        }
    }
}

// endregion: --- Support

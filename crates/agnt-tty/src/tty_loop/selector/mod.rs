//! The selector: the row pool, the query, the highlight, and the filter.
//!
//! One model serves every pool the mode opens: the palette over the host's own
//! command list, the model list over the config's catalog, and the level list
//! over the levels one model lists. The model owns only the choosing — the query
//! text, the highlighted row, and the rows the query leaves — while the kind
//! names which pool it draws and what a confirmed row means.
//!
//! The rows carry the facts their pickers' tables draw and the section each groups
//! under, so the block's heads come from the render layer's section walk over the
//! rows the query leaves and are never stored as rows of their own. A press skips
//! them, because the highlight indexes the options alone.
//!
//! A row that opens a second pool keeps the pool it came from, so `Esc` on the level
//! step returns to the model list with the row it came from still highlighted.

// region:    --- Modules

mod facts;
mod model;

pub(crate) use facts::{AgentRowFacts, ModelRowFacts, RowFacts, SelectorOption, SelectorRow};
pub use model::SelectorKind;
pub(crate) use model::{SelectorModel, SelectorStep, fuzzy_matches};

// endregion: --- Modules

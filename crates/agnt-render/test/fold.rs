//! The record → entry mapping, over real kernel records.
//!
//! Every test folds a record sequence into a `TestList` and asserts the entry list
//! both surfaces now share. Each topical group lives in its own file under
//! `test/fold/`, and the fixtures they share live in `test/fold/support.rs`.

// region:    --- Modules

#[path = "fold/notice.rs"]
mod notice;
#[path = "fold/prompt.rs"]
mod prompt;
#[path = "fold/streams.rs"]
mod streams;
#[path = "fold/support.rs"]
mod support;
#[path = "fold/tool_cards.rs"]
mod tool_cards;
#[path = "fold/tools.rs"]
mod tools;

// endregion: --- Modules

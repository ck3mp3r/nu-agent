//! The views' goldens: each block is a function of its model, the width it paints
//! at, and the ink the mode resolved — and nothing else.
//!
//! Every block's bytes are pinned twice: a colours-off golden asserts the text,
//! and the `ink` goldens assert which theme role each span wears. The two together
//! are the contract: the text is the text at any colour setting.

// region:    --- Modules

mod band;
mod chrome_margin;
mod footer;
mod footer_facts;
mod footer_wrap;
mod frame;
mod gate;
mod ink;
mod live;
mod queue;
mod reports;

#[path = "selector/test.rs"]
mod selector;

mod support;

// endregion: --- Modules

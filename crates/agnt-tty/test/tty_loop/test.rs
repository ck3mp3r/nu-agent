//! The loop's runtime side and its state machine: what the reader decodes, what
//! the executor performs, what `update` decides, and what the views paint.

// region:    --- Modules

mod band;
mod blocks;
mod executor;
mod facts;
mod host;
mod host_blocks;
mod host_switch;

#[path = "model/test.rs"]
mod model;

#[path = "paint/test.rs"]
mod paint;
#[path = "picker/test.rs"]
mod picker;
mod reader;
mod support;
mod support_executors;
mod support_log;
mod view;

// endregion: --- Modules

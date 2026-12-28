//! The info panels: the rows `/mcp`, `/plugins`, `/skills`, and `/tools` paint, drawn from
//! the cells the mode read.
//!
//! Each panel is one drawer impl on its datum, so these are the tests that hold the line
//! between what the runtime reported and what the terminal prints: the cells come in, every
//! word below is the surface's. The panels are ports of the TUI's info panels, so their
//! goldens are the panel's structure as text: the title with its controls line or the query
//! line, the column names, one row per entry with the highlighted one marked, and the
//! highlighted entry's details.

// region:    --- Modules

mod mcp;
mod plugins;
mod skills;
mod support;
mod tools;

// endregion: --- Modules

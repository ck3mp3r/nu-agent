//! The loop's info panels: the rows a slash command prints, drawn from the cells the
//! mode read.
//!
//! One impl per datum, at the surface's one drawer seam. The mode ships what the
//! runtime reported — each server's lifecycle and the tools it makes visible, the
//! discovered skill catalog, each plugin's declarations and disposition — and every
//! word below is this module's.
//!
//! A panel paints in the composer's place rather than above it: the panel is what the
//! user is reading, and it takes the keys the composer would otherwise take. The two
//! interactive tables carry the panel's own paint state — the filter in the head row and
//! the highlight on the row a press would apply — while the read-only ones draw their body
//! and nothing else.
//!
//! A row carries the role each part plays, and the seam paints it: no row here
//! composes an escape.

// region:    --- Modules

mod mcp;
mod plugins;
mod skills;
mod table;
mod tools;

// endregion: --- Modules

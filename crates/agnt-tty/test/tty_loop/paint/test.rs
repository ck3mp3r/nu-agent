//! The paint: its arithmetic, and the stream the host writes with it.
//!
//! Split by subject. The arithmetic is pure — the rows a block takes, the pane row
//! the live region stands on, the bytes that erase it — the stream is the byte
//! recorder's reading of what the host actually wrote, and the overlay is what that
//! stream holds while a picker or a gate card stands in the composer's place.

// region:    --- Modules

#[cfg(test)]
#[path = "arithmetic.rs"]
mod arithmetic;

#[cfg(test)]
#[path = "overlay.rs"]
mod overlay;

#[cfg(test)]
#[path = "panels.rs"]
mod panels;

#[cfg(test)]
#[path = "stream.rs"]
mod stream;

#[cfg(test)]
#[path = "support.rs"]
mod support;

// endregion: --- Modules

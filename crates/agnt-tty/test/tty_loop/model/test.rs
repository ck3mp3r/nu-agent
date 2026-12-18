//! The updater's decision table: every arm as a key sequence into
//! `(model, message)` and the model delta plus the returned effect.
//!
//! The table is split by the surface a key reaches: the prompt line, the slash
//! palette, the permission gate, the palette's filter, the resize, and the cancel
//! gesture the prompt line carries.

// region:    --- Modules

#[cfg(test)]
#[path = "composer.rs"]
mod composer;

#[cfg(test)]
#[path = "cancel.rs"]
mod cancel;

#[cfg(test)]
#[path = "defer.rs"]
mod defer;

#[cfg(test)]
#[path = "filter.rs"]
mod filter;

#[cfg(test)]
#[path = "gate.rs"]
mod gate;

#[cfg(test)]
#[path = "launcher.rs"]
mod launcher;

#[cfg(test)]
#[path = "palette.rs"]
mod palette;

#[cfg(test)]
#[path = "panel.rs"]
mod panel;

#[cfg(test)]
#[path = "quit.rs"]
mod quit;

#[cfg(test)]
#[path = "rails.rs"]
mod rails;

#[cfg(test)]
#[path = "resize.rs"]
mod resize;

#[cfg(test)]
#[path = "support.rs"]
mod support;

#[cfg(test)]
#[path = "session.rs"]
mod session;

#[cfg(test)]
#[path = "stats.rs"]
mod stats;

#[cfg(test)]
#[path = "status.rs"]
mod status;

// endregion: --- Modules

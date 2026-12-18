//! The host's cycle, driven by an injected channel and an effect recorder: no
//! terminal, no reader thread, no turn.
//!
//! The fixtures here drive every host sibling: one recording writer, one channel,
//! one effect recorder.
//!
//! The suites themselves sit in topical sub-files below this one: `fixtures` for the
//! host, its writer and its channel, `channel` for the loop's closed end, `boot` for
//! the opening banner, `animation` for the spinner's beat, `streamed_turn` for the
//! frame's rows and the prompts echoed around them, and `boundary_pair` for the
//! echo's gap under a settled reply. The fixtures are re-exported here, so a sibling
//! suite reads them through `host` alone.

// region:    --- Modules

#[cfg(test)]
#[path = "host/animation.rs"]
mod animation;

#[cfg(test)]
#[path = "host/boot.rs"]
mod boot;

#[cfg(test)]
#[path = "host/boundary_pair.rs"]
mod boundary_pair;

#[cfg(test)]
#[path = "host/channel.rs"]
mod channel;

#[cfg(test)]
#[path = "host/fixtures.rs"]
mod fixtures;

#[cfg(test)]
#[path = "host/streamed_turn.rs"]
mod streamed_turn;

pub(crate) use fixtures::*;

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

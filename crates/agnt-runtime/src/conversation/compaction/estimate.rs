//! The token estimate the compaction trigger compares against the model's input
//! limit.

use core::borrow::Borrow;

use rig_memory::request_tokens;

use crate::types::Message;

// region:    --- Functions

/// The tokens the next request would send: the messages, and the request's fixed
/// inputs — the session's system preamble and its tool definitions as JSON —
/// when the run carries them.
///
/// rig counts both alongside the messages at its 3.5 characters a token
/// (rig-memory-0.47.2/src/compaction/pi.rs:165-186). With an `anchor` the
/// provider's own reported count already holds them, so rig adds only the
/// messages sent since; the anchor is the usage of a request that sent the same
/// preamble and tools.
///
/// A missing or blank preamble and an empty tool set count as no input at all,
/// so a run that carries neither estimates its messages alone.
pub(crate) fn estimate_request_tokens(
    messages: &[impl Borrow<Message>],
    anchor: Option<(u64, usize)>,
    system: Option<&str>,
    tools: Option<&str>,
) -> u64 {
    let system = system.filter(|text| !text.is_empty());
    let tools = tools.filter(|text| !text.is_empty());
    request_tokens((system, tools), messages, anchor)
}

// endregion: --- Functions

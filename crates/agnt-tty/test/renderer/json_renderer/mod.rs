//! The JSON surface's golden lines: one fixture per event kind.
//!
//! Every fixture states the whole line byte for byte, so a field that moves, a
//! key that changes order, or a level that changes value fails here.

// region:    --- Modules

mod surface;
mod tiers;
mod tools;
mod turn;

// endregion: --- Modules

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

use agnt_kernel::{ToolCall, ToolSource};

use crate::policy::{ContentTier, Verbosity};

/// The stamp every fixture carries: a golden line can only state bytes when its
/// clock is fixed.
const TS: i64 = 1_734_100_000_000;

/// The fixed clock.
fn fixed_clock() -> i64 {
    TS
}

// region:    --- Test Support

/// A renderer over `sink` with a fixed clock.
fn renderer(sink: &mut Vec<u8>, policy: UiPolicy) -> JsonLogRenderer<&mut Vec<u8>> {
    JsonLogRenderer::new(sink, policy, fixed_clock)
}

/// The policy at one bodies setting, at the ordinary verbosity.
fn policy(bodies: bool) -> UiPolicy {
    policy_at(if bodies {
        ContentTier::Bodies
    } else {
        ContentTier::Calls
    })
}

/// The policy at one tier, with nothing suppressed.
fn policy_at(tier: ContentTier) -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier,
    }
}

/// A call of `name` with no arguments.
fn tool_call(name: &str) -> ToolCall {
    ToolCall::new(name, ToolSource::Builtin, "{}")
}

/// The captured output as text.
fn output(bytes: Vec<u8>) -> Result<String> {
    Ok(String::from_utf8(bytes)?)
}

/// The last line the run drew.
fn last_line(out: &str) -> Result<&str> {
    out.lines()
        .last()
        .ok_or_else(|| "should have drawn a line".into())
}

// endregion: --- Test Support

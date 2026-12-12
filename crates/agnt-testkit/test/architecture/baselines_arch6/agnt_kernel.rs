//! The ARCH-6 rows recorded for `agnt-kernel`.

pub const ROWS: &[&str] = &[
    "ARCH-6 agnt-kernel/src/bus/cancel.rs:13: `Cancel` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/channel.rs:66: `Metrics` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/channel.rs:76: `NoMetrics` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/events.rs:318: `WorkerPhase` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/ring.rs:129: `Ring` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/ring.rs:210: `Strict` has no consumer outside `agnt-kernel`",
];

/// The impl-member rows: a `pub` member on a type this crate surfaces, with no
/// consumer outside it.
pub const MEMBER_ROWS: &[&str] = &[
    "ARCH-6 agnt-kernel/src/builtin.rs:70: `of_name` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/channel.rs:168: `with_metrics` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/channel.rs:245: `channel_with_metrics` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/channel.rs:315: `channel_with_metrics` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/control.rs:38: `subscriber_count` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/facts.rs:75: `capacity` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/facts.rs:104: `subscriber_count` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/lifecycle.rs:38: `subscriber_count` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/narration.rs:33: `capacity` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/narration.rs:48: `subscriber_count` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/ring.rs:135: `with_capacity` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/ring.rs:169: `subscriber_count` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/ring.rs:238: `subscriber_count` has no consumer outside `agnt-kernel`",
    "ARCH-6 agnt-kernel/src/bus/stream.rs:70: `subscriber_count` has no consumer outside `agnt-kernel`",
];

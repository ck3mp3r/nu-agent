//! The ARCH-6 rows recorded for `agnt-tty`.

pub const ROWS: &[&str] = &[
    "ARCH-6 agnt-tty/src/ansi.rs:7: `style_text` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/formatter.rs:16: `ToolEndView` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/markdown_buffer.rs:10: `StreamingMarkdownBuffer` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/renderer/backend.rs:24: `TtyBackend` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/spinner.rs:9: `SpinnerState` has no consumer outside `agnt-tty`",
];

/// The impl-member rows: a `pub` member on a type this crate surfaces, with no
/// consumer outside it.
pub const MEMBER_ROWS: &[&str] = &[
    "ARCH-6 agnt-tty/src/policy.rs:88: `allows_spinner` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/renderer/backend.rs:45: `with_now_millis` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/renderer/backend.rs:57: `line_count` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/spinner.rs:22: `is_enabled` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/spinner.rs:26: `is_active` has no consumer outside `agnt-tty`",
    "ARCH-6 agnt-tty/src/spinner.rs:36: `stop` has no consumer outside `agnt-tty`",
];

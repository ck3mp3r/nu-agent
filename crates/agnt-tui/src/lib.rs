pub mod interaction;
pub mod interactive;
pub mod markdown;
pub mod platform;
pub mod rendering;
pub mod runtime;
pub mod state;
pub mod widgets;

pub(crate) mod view;

#[cfg(test)]
#[path = "../test/architecture/test.rs"]
mod architecture_test;

#[cfg(test)]
#[path = "../test/architecture/push_entry.rs"]
mod architecture_push_entry_test;

#[cfg(test)]
#[path = "../test/renderer.rs"]
mod renderer_test;

#[cfg(test)]
#[path = "../test/support.rs"]
pub(crate) mod test_support;

// Re-export primary public types
pub use interactive::TuiInteractiveUi;
pub use widgets::RatatuiBackend;

// Re-export the runtime pieces the CLI's TUI mode drives (terminal backend and
// runtime renderer)
pub use runtime::{
    AnsiTerminalBackend, ClipboardMode, HybridTerminalEvents, RuntimeRunError, TuiRuntimeRenderer,
    run_with_terminal_restore,
};

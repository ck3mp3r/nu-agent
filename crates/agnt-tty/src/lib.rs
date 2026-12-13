pub mod ansi;
pub mod factory;
pub mod formatter;
pub mod log_format;
pub mod markdown_buffer;
pub mod policy;
pub mod renderer;
pub mod spinner;
pub mod transcript_view;

pub use factory::{StderrUiFactory, UiRendererFactory};
pub use log_format::{LogFormat, LogSurface};
pub use policy::{UiPolicy, Verbosity};
pub use renderer::backend::TtyBackend;
pub use renderer::{RenderInput, UiRenderer};

#[cfg(test)]
#[path = "../test/factory.rs"]
mod factory_test;
#[cfg(test)]
#[path = "../test/formatter.rs"]
mod formatter_test;
#[cfg(test)]
#[path = "../test/spinner.rs"]
mod spinner_test;

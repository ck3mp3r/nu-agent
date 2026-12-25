//! The plugin's edge over the runtime's error vocabulary.
//!
//! The runtime answers with its own error type; a plugin command answers with
//! the labeled error the Nu shell reports. The conversion happens once, here,
//! and the message and the detail sentences the runtime carried reach the
//! caller unchanged.

// region:    --- Modules

use agnt_runtime::RuntimeError;
use nu_protocol::{LabeledError, Span};

// endregion: --- Modules

// region:    --- Functions

/// Convert a runtime failure into the labeled error a plugin command answers.
///
/// The message becomes the error's sentence. The detail sentence a site wrote
/// beside it becomes the label at `span`, and the remedy sentence, when the
/// runtime carried one, rides beside it as the error's help.
pub(crate) fn plugin_error(error: RuntimeError, span: Span) -> LabeledError {
    match error {
        RuntimeError::Custom(message) => LabeledError::new(message),
        RuntimeError::Labeled {
            message,
            label,
            help,
        } => {
            let mut labeled = LabeledError::new(message);
            if let Some(label) = label {
                labeled = labeled.with_label(label, span);
            }
            if let Some(help) = help {
                labeled = labeled.with_help(help);
            }
            labeled
        }
    }
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../test/error.rs"]
mod error_test;

// endregion: --- Tests

//! The runtime's error type: what a runtime-facing call answers when it fails.
//!
//! The runtime's own vocabulary carries the failure: the message a caller reports,
//! the detail sentence a site wrote beside it, and the remedy sentence that follows
//! it. No engine's error type enters here, so a backend stays an implementation
//! detail of the layer that owns it.

// region:    --- Types

/// Why a runtime-facing call failed.
///
/// The message rides `Display`, so a consumer that reports the failure reads it
/// with the same call whichever variant the failure is. A site that wrote a detail
/// sentence beside the message carries it in [`RuntimeError::Labeled`], and the
/// remedy sentence that follows the message rides with it. No source span travels:
/// the surface that reports the failure owns its own span.
#[derive(Debug, Clone, thiserror::Error)]
pub enum RuntimeError {
    /// A failure without further structure.
    #[error("{0}")]
    Custom(String),
    /// A failure the message names, with a detail sentence beside it.
    ///
    /// `label` is the sentence a site wrote beside the message; `help` is the
    /// remedy sentence that follows the message to the user. Each is `None` when
    /// the site gave none.
    #[error("{message}")]
    Labeled {
        /// The message the caller reports.
        message: String,
        /// The detail sentence the site wrote beside the message, when it wrote
        /// one.
        label: Option<String>,
        /// The remedy sentence that follows the message, when the site gave one.
        help: Option<String>,
    },
}

/// What the runtime's own constructs answer.
pub type Result<T> = core::result::Result<T, RuntimeError>;

// endregion: --- Types

// region:    --- RuntimeError: Constructors

impl RuntimeError {
    /// A failure the message names, with a detail sentence beside it.
    ///
    /// Crate-only: a consumer reads the failure, and the surface that reports it
    /// keeps its own span.
    pub(crate) fn labeled(message: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Labeled {
            message: message.into(),
            label: Some(label.into()),
            help: None,
        }
    }
}

// endregion: --- RuntimeError: Constructors

// region:    --- Tests

#[cfg(test)]
#[path = "../test/error.rs"]
mod error_test;

// endregion: --- Tests

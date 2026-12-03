//! Why a session's engine did not answer.

// region:    --- Modules

use std::time::Duration;

use nu_protocol::{CompileError, ShellError};

use crate::session::blocking::PoolError;

// endregion: --- Modules

// region:    --- Types

/// Why the session's engine did not answer.
///
/// [`ShellError`] is 192 bytes, which trips the `result_large_err` lint on every
/// `Result` the engine answers. The two variants that carry one box it, so the
/// error stays pointer-sized.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The plugin script could not be read from its own path.
    #[error("the plugin script `{path}` could not be read: {message}")]
    Read {
        /// The script the host tried to read.
        path: String,
        /// Why the read failed.
        message: String,
    },
    /// The session's command surface could not be committed to its state.
    #[error("the plugin surface cannot be committed to the session: {0}")]
    Surface(#[source] Box<ShellError>),
    /// The script did not parse, or did not evaluate.
    #[error("the plugin did not evaluate: {0}")]
    Eval(#[source] Box<ShellError>),
    /// A pipeline of the script, or a `def` body in it, did not compile to IR.
    #[error("the plugin did not compile: {0}")]
    Compile(#[from] CompileError),
    /// The script defines no command the manifest declared.
    #[error("the plugin defines no command `{0}`")]
    MissingCommand(String),
    /// A declared tool's arguments do not fit the command that implements it.
    #[error("the declared tool `{command}` cannot take these arguments: {message}")]
    Arguments {
        /// The declared tool whose call could not be built.
        command: String,
        /// Why the arguments do not fit the command's parameters.
        message: String,
    },
    /// The blocking pool did not answer.
    #[error("the plugin's eval never ran: {0}")]
    Pool(#[from] PoolError),
    /// A handler did not answer within its deadline.
    #[error("the plugin handler did not answer within {0:?}")]
    Deadline(Duration),
}

/// What the engine's own constructs answer.
pub type Result<T> = core::result::Result<T, EngineError>;

// endregion: --- Types

// region:    --- EngineError: Constructors

impl EngineError {
    /// The script did not parse, or did not evaluate.
    pub(super) fn eval(error: ShellError) -> Self {
        Self::Eval(Box::new(error))
    }
}

// endregion: --- EngineError: Constructors

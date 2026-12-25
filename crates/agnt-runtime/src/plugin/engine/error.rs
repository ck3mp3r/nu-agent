//! Why a session's engine did not answer.

// region:    --- Modules

use std::time::Duration;

#[cfg(feature = "plugin-nu")]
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
    #[cfg(feature = "plugin-nu")]
    #[error("the plugin surface cannot be committed to the session: {0}")]
    Surface(#[source] Box<ShellError>),
    /// The script did not parse, or did not evaluate.
    #[cfg(feature = "plugin-nu")]
    #[error("the plugin did not evaluate: {0}")]
    Eval(#[source] Box<ShellError>),
    /// A pipeline of the script, or a `def` body in it, did not compile to IR.
    #[cfg(feature = "plugin-nu")]
    #[error("the plugin did not compile: {0}")]
    Compile(#[from] CompileError),
    /// The script did not evaluate: the Lua runtime's own failure text.
    #[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
    #[error("the plugin did not evaluate: {0}")]
    Lua(String),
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
    #[cfg(feature = "plugin-nu")]
    pub(super) fn eval(error: ShellError) -> Self {
        Self::Eval(Box::new(error))
    }
}

// endregion: --- EngineError: Constructors

// region:    --- Froms

impl From<&EngineError> for agnt_kernel::ErrorRecord {
    /// The failure record the engine's own error states.
    ///
    /// The variant is the classification: a command the script does not define is
    /// `NotFound`, arguments that do not fit the command are `InvalidArgs`, an
    /// expired handler is `Timeout`, a pool that never answered is `Provider`, and
    /// every other failure is `Other`. One variant splits further: an `Eval`
    /// failure the script raised itself with `error make` is `ToolResultError`,
    /// carrying the script's own sentence unwrapped; any other `Eval` failure is
    /// the engine's own and stays `Other` with the wrapper sentence. Otherwise the
    /// message is the variant's own `Display` sentence, and no structured payload
    /// rides beside it.
    fn from(error: &EngineError) -> Self {
        use agnt_kernel::ToolErrorKind;

        #[cfg(feature = "plugin-nu")]
        if let EngineError::Eval(carried) = error
            && let Some(message) = script_raised(carried)
        {
            return Self {
                kind: ToolErrorKind::ToolResultError,
                message: message.to_string(),
                details: None,
            };
        }
        let kind = match error {
            EngineError::MissingCommand(_) => ToolErrorKind::NotFound,
            EngineError::Arguments { .. } => ToolErrorKind::InvalidArgs,
            EngineError::Deadline(_) => ToolErrorKind::Timeout,
            EngineError::Pool(_) => ToolErrorKind::Provider,
            EngineError::Read { .. } => ToolErrorKind::Other,
            #[cfg(feature = "plugin-nu")]
            EngineError::Surface(_) | EngineError::Eval(_) | EngineError::Compile(_) => {
                ToolErrorKind::Other
            }
            #[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
            EngineError::Lua(_) => ToolErrorKind::Other,
        };
        Self {
            kind,
            message: error.to_string(),
            details: None,
        }
    }
}

// endregion: --- Froms

// region:    --- Support

/// The sentence a script raised with `error make`, when `carried` is one.
///
/// `error make` builds a labeled error: the record's `code` field is absent unless
/// the script names one, and an absent code becomes no code at all. The engine's
/// own labeled failures carry theirs (a type mismatch, a command's own failure),
/// so a labeled error under no code — or under the code the command documents as
/// its default — is the script reporting a failure of its own. The inner `msg` is
/// the plugin's own sentence; the wrapper the host writes never reaches it.
#[cfg(feature = "plugin-nu")]
fn script_raised(carried: &ShellError) -> Option<&str> {
    let ShellError::LabeledError(labeled) = carried else {
        return None;
    };
    match labeled.code.as_deref() {
        None | Some("nu::shell::error") => Some(labeled.msg.as_str()),
        Some(_) => None,
    }
}

// endregion: --- Support

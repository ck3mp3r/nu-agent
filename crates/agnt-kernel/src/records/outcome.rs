//! The settled-outcome vocabulary: why a call has no result, the failure record
//! that states it, and the outcome itself.

// region:    --- Modules

use std::str::FromStr;

use super::{ToolErrorKind, ToolStatus};

// endregion: --- Modules

// region:    --- Types

/// One settled call's failure, as the model and the surfaces read it.
///
/// The variant says the call failed or produced no result; this record says what
/// went wrong: the classification a surface prints, the producer's sentence, and
/// the structured payload when it carried one. `details` is the producer's own
/// data; it never rides inside `message`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ErrorRecord {
    /// The classification a surface prints beside the call.
    pub kind: ToolErrorKind,
    /// The producer's own sentence. Empty when the producer stated none.
    pub message: String,
    /// The structured payload the failure carried, when it carried one.
    pub details: Option<serde_json::Value>,
}

/// One settled call: its disposition as the variant, its content as `text`.
///
/// The variant is the disposition — a consumer matches it and never reads a
/// status field. The record carries one content face: `text` is the result as
/// the model received it, and every surface derives its display from it. What
/// that content is — plain prose, or the JSON a typed tool returns — is the tool
/// kind's answer, which the drawer reads on use; nothing here decides it.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolOutcome {
    /// The call ran and produced this result.
    Success {
        /// The result as the model received it.
        text: String,
    },
    /// The call ran and failed.
    Failed {
        /// The result as the model received it: the failure it was shown.
        text: String,
        /// What went wrong.
        error: ErrorRecord,
    },
    /// The call produced no result: a gate skip, a cancel, or a stop.
    Cancelled {
        /// The result as the model received it.
        text: String,
        /// Why the call produced no result.
        error: ErrorRecord,
    },
}

// endregion: --- Types

// region:    --- ErrorRecord: Constructors

impl ErrorRecord {
    /// A failure record: the classification and the producer's own sentence,
    /// carrying no structured payload.
    pub fn new(kind: ToolErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            details: None,
        }
    }

    /// The same record, carrying the structured payload the failure produced.
    ///
    /// The payload stays its own field: it never joins the sentence.
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }
}

// endregion: --- ErrorRecord: Constructors

// region:    --- Impls

impl ToolErrorKind {
    /// The stable wire name of this classification.
    ///
    /// One table for the eleven variants: the name a payload carries and the name
    /// [`Self::from_str`] reads back are the same string, so a classification
    /// cannot drift between the live record and the replayed one.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArgs => "invalid_args",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::NotFound => "not_found",
            Self::PermissionDenied => "permission_denied",
            Self::RateLimited => "rate_limited",
            Self::Provider => "provider",
            Self::Network => "network",
            Self::Other => "other",
            Self::ToolResultError => "tool_result_error",
            Self::Denied => "denied",
        }
    }
}

impl ToolOutcome {
    /// The disposition this outcome carries, derived from its variant — never
    /// stored beside it.
    pub fn status(&self) -> ToolStatus {
        match self {
            Self::Success { .. } => ToolStatus::Success,
            Self::Failed { .. } => ToolStatus::Failed,
            Self::Cancelled { .. } => ToolStatus::Cancelled,
        }
    }

    /// The result as the model received it: the one content face.
    pub fn text(&self) -> &str {
        match self {
            Self::Success { text } | Self::Failed { text, .. } | Self::Cancelled { text, .. } => {
                text
            }
        }
    }

    /// What went wrong, for a failed call or one that produced no result.
    ///
    /// `None` for a success: an outcome the call produced carries no failure
    /// record.
    pub fn error(&self) -> Option<&ErrorRecord> {
        match self {
            Self::Success { .. } => None,
            Self::Failed { error, .. } | Self::Cancelled { error, .. } => Some(error),
        }
    }
}

// endregion: --- Impls

// region:    --- Froms

impl FromStr for ToolErrorKind {
    /// No failure value: a text that names no variant names no classification,
    /// and the caller's rule decides what an unclassified row is.
    type Err = ();

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "invalid_args" => Ok(Self::InvalidArgs),
            "timeout" => Ok(Self::Timeout),
            "cancelled" => Ok(Self::Cancelled),
            "not_found" => Ok(Self::NotFound),
            "permission_denied" => Ok(Self::PermissionDenied),
            "rate_limited" => Ok(Self::RateLimited),
            "provider" => Ok(Self::Provider),
            "network" => Ok(Self::Network),
            "other" => Ok(Self::Other),
            "tool_result_error" => Ok(Self::ToolResultError),
            "denied" => Ok(Self::Denied),
            _ => Err(()),
        }
    }
}

// endregion: --- Froms

// region:    --- Serde

impl serde::Serialize for ToolErrorKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for ToolErrorKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let name = String::deserialize(deserializer)?;
        Self::from_str(&name)
            .map_err(|()| serde::de::Error::custom(format!("unknown tool error kind: {name}")))
    }
}

// endregion: --- Serde

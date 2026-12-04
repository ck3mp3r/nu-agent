//! The persisted form of a permission record: the facts the store keeps, and
//! the content a replay derives again rather than reads back.

use super::{PermissionRecord, ToolCall, ToolName, ToolSource};

// region:    --- ToolCall

/// The call as JSON carries it: the identity the call was constructed from,
/// never the id derived from it.
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredToolCall {
    name: ToolName,
    source: ToolSource,
    arguments: String,
}

impl serde::Serialize for ToolCall {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        StoredToolCall {
            name: self.name.clone(),
            source: self.source,
            arguments: self.arguments.clone(),
        }
        .serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for ToolCall {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let stored = StoredToolCall::deserialize(deserializer)?;
        Ok(Self::new(stored.name, stored.source, stored.arguments))
    }
}

// endregion: --- ToolCall

// region:    --- PermissionRecord

impl PermissionRecord {
    /// The record as the store keeps it, when it narrates a card.
    ///
    /// `Requested` and `AutoResolved` are the two card-bearing variants: each
    /// keeps its facts and drops the rendered `preview`, because a replay
    /// derives the card again rather than reads it back. Every variant that
    /// narrates no card answers `None`, so a settle writes no row for it.
    pub fn stored_form(self) -> Option<Self> {
        match self {
            Self::Requested {
                request_id,
                call,
                rule_identity,
                scope,
                pattern,
                target_field,
                mode,
                summary,
                shows_preview,
                preview: _,
            } => Some(Self::Requested {
                request_id,
                call,
                rule_identity,
                scope,
                pattern,
                target_field,
                mode,
                summary,
                shows_preview,
                preview: None,
            }),
            Self::AutoResolved {
                rule_identity,
                action,
                reason,
                call_id,
                shows_preview,
                preview: _,
            } => Some(Self::AutoResolved {
                rule_identity,
                action,
                reason,
                call_id,
                shows_preview,
                preview: None,
            }),
            Self::Decided { .. }
            | Self::TimedOut { .. }
            | Self::Ignored { .. }
            | Self::Cancelled { .. } => None,
        }
    }

    /// The same card-bearing record, carrying `content` as the card's rendered
    /// preview.
    ///
    /// The store keeps the facts without it; a replay derives the content again
    /// and puts it back here, so the drawer is handed one shape whether the
    /// record is live or replayed. A variant that narrates no card carries no
    /// preview, so it is returned unchanged.
    pub fn with_preview(self, content: Option<String>) -> Self {
        match self {
            Self::Requested {
                request_id,
                call,
                rule_identity,
                scope,
                pattern,
                target_field,
                mode,
                summary,
                shows_preview,
                preview: _,
            } => Self::Requested {
                request_id,
                call,
                rule_identity,
                scope,
                pattern,
                target_field,
                mode,
                summary,
                shows_preview,
                preview: content,
            },
            Self::AutoResolved {
                rule_identity,
                action,
                reason,
                call_id,
                shows_preview,
                preview: _,
            } => Self::AutoResolved {
                rule_identity,
                action,
                reason,
                call_id,
                shows_preview,
                preview: content,
            },
            other => other,
        }
    }
}

// endregion: --- PermissionRecord

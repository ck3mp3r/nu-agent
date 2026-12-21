use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::part::Part;
use super::role::Role;

// ---------------------------------------------------------------------------
// Message (A2A spec §4.1.4)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    #[serde(deserialize_with = "deserialize_parts")]
    pub parts: Vec<Part>,
    #[serde(rename = "messageId")]
    pub message_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, Value>>,
}

impl Message {
    /// An agent-authored message carrying `text` as its single part.
    pub(crate) fn agent_text(text: &str) -> Self {
        Self {
            role: Role::Agent,
            parts: vec![Part::Text {
                text: text.to_string(),
            }],
            message_id: uuid::Uuid::new_v4().to_string(),
            extensions: None,
            metadata: None,
        }
    }
}

// region:    --- Support

/// Deserialize the `parts` array, refusing an empty one.
///
/// Spec §2.2 defines a message as one or more Parts, and §5.7 requires a
/// required array to carry at least one element.
fn deserialize_parts<'de, D>(deserializer: D) -> Result<Vec<Part>, D::Error>
where
    D: Deserializer<'de>,
{
    let parts = Vec::<Part>::deserialize(deserializer)?;
    if parts.is_empty() {
        return Err(serde::de::Error::custom(
            "message field 'parts' must contain at least one part",
        ));
    }
    Ok(parts)
}

// endregion: --- Support

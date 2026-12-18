use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::serde_helpers::{deserialize_rfc3339_flexible, serialize_rfc3339_z};

// ---------------------------------------------------------------------------
// Push notification configs
// ---------------------------------------------------------------------------

/// A webhook push notification configuration for a task.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PushNotificationConfig {
    pub id: String,
    pub url: String,
    #[serde(rename = "taskId")]
    pub task_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authentication: Option<PushAuthenticationInfo>,
    #[serde(rename = "createdAt")]
    #[serde(
        serialize_with = "serialize_rfc3339_z",
        deserialize_with = "deserialize_rfc3339_flexible"
    )]
    pub created_at: DateTime<Utc>,
}

/// Authentication information for a push notification webhook.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PushAuthenticationInfo {
    #[serde(flatten)]
    pub scheme: PushAuthScheme,
}

/// Authentication scheme for push notification webhooks.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "scheme")]
pub enum PushAuthScheme {
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    Custom {
        name: String,
        #[serde(rename = "credentials")]
        credentials: serde_json::Value,
    },
}

impl PushAuthScheme {
    /// This scheme applied to the webhook request it authorizes.
    ///
    /// A custom scheme has no direct webhook form, so it leaves the request
    /// untouched and says so; the credential stays in the config, never on the
    /// wire.
    pub(crate) fn apply_to(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self {
            Self::Bearer { token } => req.header("Authorization", format!("Bearer {token}")),
            Self::Basic { username, password } => req.basic_auth(username, Some(password)),
            Self::Custom { .. } => {
                log::warn!("custom push auth scheme not supported for webhook delivery");
                req
            }
        }
    }
}

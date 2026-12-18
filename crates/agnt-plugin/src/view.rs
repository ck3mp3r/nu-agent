//! The plugin host's words: how this surface words the data a command emits.
//!
//! A command ships `nu_protocol::Value` records, and the words those records
//! carry — an auth kind, an auth state, a message's role — are this surface's
//! choices, never the record's own text. Each is a method on the datum it words,
//! through one local trait per vocabulary: the receiver is a foreign type, so the
//! trait is the orphan-legal seam, and the concrete type is known at every call
//! site, so the dispatch stays static.
//!
//! The two traits carry no method in common and are separate for that reason. The
//! MCP-auth words belong to the `agent mcp auth` family, and the transcript
//! projection to `agent session inspect`; a shared trait would have to give every
//! datum a method it does not draw.

use agnt_runtime::tools::mcp::config::McpAuthConfig;
use agnt_runtime::types::{AssistantContent, Message, UserContent};
use oauth2::TokenResponse;
use rmcp::transport::auth::StoredCredentials;

// region:    --- Types

/// The OAuth client fields an auth config carries.
///
/// The config's own data, read out of the variant once so that a caller which
/// needs the fields never matches the enum to get them.
#[derive(Debug)]
pub(crate) struct OAuthFields<'a> {
    pub client_id: &'a Option<String>,
    pub client_secret: &'a Option<String>,
    pub scope: &'a Option<String>,
    pub redirect_uri: &'a Option<String>,
}

/// The words this host prints for an MCP server's auth config, and the fields it
/// reads out of it.
///
/// The auth commands own this vocabulary: the status row's `auth_type` column,
/// the login refusal that names the type it got, and the status sentence an
/// operator reads. The variant is the answer, so nothing outside this impl
/// matches the enum.
pub(crate) trait McpAuthView {
    /// The kind word: the status row's `auth_type` column, and the type named
    /// when a server cannot log in.
    fn label(&self) -> &'static str;

    /// The state sentence at `now`, in seconds since the epoch.
    fn status(&self, creds: Option<&StoredCredentials>, now: u64) -> String;

    /// The client fields an OAuth config carries. A config that authorizes
    /// another way carries none.
    fn oauth_fields(&self) -> Option<OAuthFields<'_>>;
}

/// The role and the text this host lists a stored message as.
///
/// The role word is this surface's choice; the text is the message's own
/// content, flattened the way the plugin's record carries it. A message that is
/// no entry of its own — a media block — answers the placeholder wording rather
/// than a rendering.
pub(crate) trait MessageView {
    /// The record's `role` and `content` columns.
    fn role_and_text(&self) -> (String, String);
}

// endregion: --- Types

// region:    --- McpAuthView: Impls

impl McpAuthView for McpAuthConfig {
    fn label(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Bearer { .. } => "bearer",
            Self::OAuth { .. } => "oauth",
        }
    }

    fn status(&self, creds: Option<&StoredCredentials>, now: u64) -> String {
        match self {
            Self::None => "no auth required".to_string(),
            Self::Bearer { .. } => "static token (from config)".to_string(),
            Self::OAuth { .. } => match creds {
                Some(creds) if creds.token_response.is_some() => {
                    let is_expired = if let Some(token_response) = creds.token_response.as_ref()
                        && let Some(expires_in) = token_response.expires_in()
                        && let Some(received_at) = creds.token_received_at
                    {
                        let expires_at = received_at + expires_in.as_secs();
                        now >= expires_at
                    } else {
                        false // No expiry info — assume valid
                    };

                    if is_expired {
                        "authenticated (token expired — will refresh)".to_string()
                    } else {
                        "authenticated (token valid)".to_string()
                    }
                }
                _ => "not authenticated (run: agent mcp auth login <name>)".to_string(),
            },
        }
    }

    fn oauth_fields(&self) -> Option<OAuthFields<'_>> {
        match self {
            Self::OAuth {
                client_id,
                client_secret,
                scope,
                redirect_uri,
            } => Some(OAuthFields {
                client_id,
                client_secret,
                scope,
                redirect_uri,
            }),
            _ => None,
        }
    }
}

// endregion: --- McpAuthView: Impls

// region:    --- MessageView: Impls

impl MessageView for Message {
    fn role_and_text(&self) -> (String, String) {
        match self {
            Self::System { content } => {
                // System content is just a string, not an enum
                ("system".to_string(), content.clone())
            }
            Self::User { content } => {
                let text = content
                    .iter()
                    .map(|c| match c {
                        UserContent::Text(t) => t.text.clone(),
                        UserContent::ToolResult(t) => format!("Tool result: {:?}", t),
                        UserContent::Image(_)
                        | UserContent::Audio(_)
                        | UserContent::Video(_)
                        | UserContent::Document(_) => "[Media content]".to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ("user".to_string(), text)
            }
            Self::Assistant(assistant) => {
                let text = assistant
                    .content
                    .iter()
                    .map(|c| match c {
                        AssistantContent::Text(t) => t.text.clone(),
                        AssistantContent::ToolCall(tc) => format!(
                            "Tool call: {} - {}",
                            tc.function.name,
                            serde_json::to_string(&tc.function.arguments).unwrap_or_default()
                        ),
                        AssistantContent::Reasoning(r) => {
                            format!("[Reasoning: {r:?}]")
                        }
                        AssistantContent::Image(_) => "[Image]".to_string(),
                        AssistantContent::Opaque(_) => "[Opaque]".to_string(),
                        _ => "[Unknown]".to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ("assistant".to_string(), text)
            }
        }
    }
}

// endregion: --- MessageView: Impls

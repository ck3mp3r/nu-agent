//! MCP OAuth credentials, authorization state and bearer tokens: the key
//! prefixes they use, and the vault methods that read and write them.

// region:    --- Modules

use rmcp::transport::auth::{StoredAuthorizationState, StoredCredentials};

use super::{STORE_PREFIX, Vault, VaultBackend, VaultError};

// endregion: --- Modules

// region:    --- Constants

/// Key prefix for MCP OAuth credentials.
const MCP_CRED_PREFIX: &str = "mcp:cred:";

/// Key prefix for MCP OAuth PKCE/CSRF state.
const MCP_STATE_PREFIX: &str = "mcp:state:";

/// Key prefix for MCP bearer tokens.
const MCP_BEARER_PREFIX: &str = "mcp:bearer:";

// endregion: --- Constants

// region:    --- Vault Impl

/// MCP secrets: OAuth credentials, PKCE/CSRF state and bearer tokens.
impl<B: VaultBackend> Vault<B> {
    // --- MCP OAuth Credentials ---

    /// Load the MCP OAuth credentials for a server.
    pub fn get_mcp_credentials(
        &self,
        server: &str,
    ) -> Result<Option<StoredCredentials>, VaultError> {
        let Some(raw) = self.backend.get(&mcp_cred_key(server))? else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_str(&raw)?))
    }

    /// Save the MCP OAuth credentials for a server.
    pub fn set_mcp_credentials(
        &self,
        server: &str,
        creds: &StoredCredentials,
    ) -> Result<(), VaultError> {
        self.backend
            .set(&mcp_cred_key(server), &serde_json::to_string(creds)?)
    }

    /// Clear the MCP OAuth credentials for a server.
    pub fn clear_mcp_credentials(&self, server: &str) -> Result<(), VaultError> {
        self.backend.delete(&mcp_cred_key(server))
    }

    // --- MCP OAuth State ---

    /// Load the PKCE/CSRF authorization state for a CSRF token.
    pub fn get_mcp_state(
        &self,
        csrf: &str,
    ) -> Result<Option<StoredAuthorizationState>, VaultError> {
        let Some(raw) = self.backend.get(&mcp_state_key(csrf))? else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_str(&raw)?))
    }

    /// Save the PKCE/CSRF authorization state for a CSRF token.
    pub fn set_mcp_state(
        &self,
        csrf: &str,
        state: &StoredAuthorizationState,
    ) -> Result<(), VaultError> {
        self.backend
            .set(&mcp_state_key(csrf), &serde_json::to_string(state)?)
    }

    /// Delete the PKCE/CSRF authorization state for a CSRF token.
    pub fn delete_mcp_state(&self, csrf: &str) -> Result<(), VaultError> {
        self.backend.delete(&mcp_state_key(csrf))
    }

    // --- MCP Bearer Tokens ---

    /// Resolve a bearer token. A `store:` value is resolved from the vault;
    /// any other value is returned unchanged.
    pub fn resolve_bearer(&self, token: &str) -> Result<String, VaultError> {
        let Some(name) = token.strip_prefix(STORE_PREFIX) else {
            return Ok(token.to_string());
        };
        let key = mcp_bearer_key(name);
        self.backend.get(&key)?.ok_or(VaultError::KeyNotFound(key))
    }
}

// endregion: --- Vault Impl

// region:    --- Support

/// Backend key for MCP OAuth credentials.
fn mcp_cred_key(server: &str) -> String {
    format!("{MCP_CRED_PREFIX}{server}")
}

/// Backend key for MCP OAuth PKCE/CSRF state.
fn mcp_state_key(csrf: &str) -> String {
    format!("{MCP_STATE_PREFIX}{csrf}")
}

/// Backend key for an MCP bearer token.
fn mcp_bearer_key(server: &str) -> String {
    format!("{MCP_BEARER_PREFIX}{server}")
}

// endregion: --- Support

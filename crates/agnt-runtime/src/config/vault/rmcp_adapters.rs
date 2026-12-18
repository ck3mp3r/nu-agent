//! The two rmcp store adapters, each delegating to the vault's typed MCP
//! methods.

// region:    --- Modules

use std::sync::Arc;

use rmcp::transport::auth::{
    AuthError, CredentialStore, StateStore, StoredAuthorizationState, StoredCredentials,
};

use super::{Vault, VaultBackend, VaultBackendKind, VaultError};

// endregion: --- Modules

// region:    --- Types

/// rmcp `CredentialStore` adapter for a single MCP server.
///
/// Holds a shared reference to the vault and the server name. Every rmcp call
/// delegates to the vault's typed MCP-credential methods.
pub struct VaultCredentialStore<B: VaultBackend = VaultBackendKind> {
    pub vault: Arc<Vault<B>>,
    pub server_name: String,
}

/// rmcp `StateStore` adapter.
///
/// Holds a shared reference to the vault. Every rmcp call delegates to the
/// vault's typed MCP-state methods.
pub struct VaultStateStore<B: VaultBackend = VaultBackendKind> {
    pub vault: Arc<Vault<B>>,
}

// endregion: --- Types

// region:    --- Vault Impl

/// The adapter factories: each hands rmcp a store driving this vault.
impl<B: VaultBackend> Vault<B> {
    /// Produce an rmcp `CredentialStore` adapter for one MCP server.
    pub fn mcp_credential_store(self: &Arc<Self>, server: &str) -> VaultCredentialStore<B> {
        VaultCredentialStore {
            vault: Arc::clone(self),
            server_name: server.to_string(),
        }
    }

    /// Produce an rmcp `StateStore` adapter.
    pub fn mcp_state_store(self: &Arc<Self>) -> VaultStateStore<B> {
        VaultStateStore {
            vault: Arc::clone(self),
        }
    }
}

// endregion: --- Vault Impl

// region:    --- VaultCredentialStore Impl

#[async_trait::async_trait]
impl<B: VaultBackend> CredentialStore for VaultCredentialStore<B> {
    async fn load(&self) -> Result<Option<StoredCredentials>, AuthError> {
        self.vault
            .get_mcp_credentials(&self.server_name)
            .map_err(to_auth_error)
    }

    async fn save(&self, credentials: StoredCredentials) -> Result<(), AuthError> {
        self.vault
            .set_mcp_credentials(&self.server_name, &credentials)
            .map_err(to_auth_error)
    }

    async fn clear(&self) -> Result<(), AuthError> {
        self.vault
            .clear_mcp_credentials(&self.server_name)
            .map_err(to_auth_error)
    }
}

// endregion: --- VaultCredentialStore Impl

// region:    --- VaultStateStore Impl

#[async_trait::async_trait]
impl<B: VaultBackend> StateStore for VaultStateStore<B> {
    async fn save(
        &self,
        csrf_token: &str,
        state: StoredAuthorizationState,
    ) -> Result<(), AuthError> {
        self.vault
            .set_mcp_state(csrf_token, &state)
            .map_err(to_auth_error)
    }

    async fn load(&self, csrf_token: &str) -> Result<Option<StoredAuthorizationState>, AuthError> {
        self.vault.get_mcp_state(csrf_token).map_err(to_auth_error)
    }

    async fn delete(&self, csrf_token: &str) -> Result<(), AuthError> {
        self.vault
            .delete_mcp_state(csrf_token)
            .map_err(to_auth_error)
    }
}

// endregion: --- VaultStateStore Impl

// region:    --- Support

/// Translate a vault failure into the rmcp auth error type.
fn to_auth_error(error: VaultError) -> AuthError {
    AuthError::InternalError(error.to_string())
}

// endregion: --- Support

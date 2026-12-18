//! Provider credentials: the stored entry shape, and the vault methods that
//! store, resolve and list them.

// region:    --- Modules

use serde::{Deserialize, Serialize};

use super::{STORE_PREFIX, Vault, VaultBackend, VaultError};

// endregion: --- Modules

// region:    --- Constants

/// Key prefix for LLM provider credentials.
const PROVIDER_PREFIX: &str = "provider:";

// endregion: --- Constants

// region:    --- Types

// -- Credential

/// A single credential entry, serialized into a backend value.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum Credential {
    ApiKey {
        key: String,
    },
    OAuth {
        access_token: String,
        refresh_token: Option<String>,
        expires_at: Option<u64>,
    },
}

// -- ProviderEntry

/// A provider credential summary, for status display.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderEntry {
    pub name: String,
    pub credential_type: CredentialType,
    pub expires_at: Option<u64>,
}

/// The kind of credential held for a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialType {
    ApiKey,
    OAuth,
}

// endregion: --- Types

// region:    --- Vault Impl

/// Provider credentials, keyed `provider:<name>`.
impl<B: VaultBackend> Vault<B> {
    /// Resolve `store:openai` to the stored key. Returns `None` when the
    /// reference is not a `store:` reference or the key is absent.
    pub fn resolve(&self, reference: &str) -> Option<String> {
        let name = reference.strip_prefix(STORE_PREFIX)?;
        let raw = self.backend.get(&provider_key(name)).ok()??;
        let credential: Credential = serde_json::from_str(&raw).ok()?;
        Some(match credential {
            Credential::ApiKey { key } => key,
            Credential::OAuth { access_token, .. } => access_token,
        })
    }

    /// Store a provider API key.
    pub fn store_api_key(&self, name: &str, key: &str) -> Result<(), VaultError> {
        let credential = Credential::ApiKey {
            key: key.to_string(),
        };
        self.backend
            .set(&provider_key(name), &serde_json::to_string(&credential)?)
    }

    /// Store a provider OAuth token.
    pub fn store_oauth(
        &self,
        name: &str,
        access: &str,
        refresh: Option<&str>,
        expires_at: Option<u64>,
    ) -> Result<(), VaultError> {
        let credential = Credential::OAuth {
            access_token: access.to_string(),
            refresh_token: refresh.map(str::to_string),
            expires_at,
        };
        self.backend
            .set(&provider_key(name), &serde_json::to_string(&credential)?)
    }

    /// Delete a provider credential. Returns `true` when a credential existed.
    pub fn remove_provider(&self, name: &str) -> Result<bool, VaultError> {
        let key = provider_key(name);
        if self.backend.get(&key)?.is_none() {
            return Ok(false);
        }
        self.backend.delete(&key)?;
        Ok(true)
    }

    /// List all provider credentials, for status display.
    pub fn list_providers(&self) -> Result<Vec<ProviderEntry>, VaultError> {
        let mut entries = Vec::new();
        for key in self.backend.list()? {
            let Some(name) = key.strip_prefix(PROVIDER_PREFIX) else {
                continue;
            };
            let Some(raw) = self.backend.get(&key)? else {
                continue;
            };
            let Ok(credential) = serde_json::from_str::<Credential>(&raw) else {
                continue;
            };
            let (credential_type, expires_at) = match credential {
                Credential::ApiKey { .. } => (CredentialType::ApiKey, None),
                Credential::OAuth { expires_at, .. } => (CredentialType::OAuth, expires_at),
            };
            entries.push(ProviderEntry {
                name: name.to_string(),
                credential_type,
                expires_at,
            });
        }
        Ok(entries)
    }
}

// endregion: --- Vault Impl

// region:    --- Support

/// Backend key for a provider credential.
fn provider_key(name: &str) -> String {
    format!("{PROVIDER_PREFIX}{name}")
}

// endregion: --- Support

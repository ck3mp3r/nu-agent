use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::config::file_backend::FileBackend;
use crate::config::keychain_backend::KeychainBackend;
use crate::utils::env_map::EnvMap;

use super::{Vault, VaultBackendKind, VaultError, VaultProbes};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The probe bound the production probes carry; these pins pass the same value
/// so they exercise the real wait, not a shortened one.
const PROBE_DEADLINE: std::time::Duration =
    std::time::Duration::from_secs(super::super::keychain_backend::KEYCHAIN_PROBE_TIMEOUT_SECS);

/// The secrets path every probe pin passes; no probe reads it.
const SECRETS_PATH: &str = "/nonexistent/secrets.json";

// region:    --- Tests

#[test]
fn test_vault_probe_auto_chain_keychain_ok_skips_file_probe() -> Result<()> {
    // -- Setup & Fixtures
    let calls = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let keychain_calls = Arc::clone(&calls);
    let file_calls = Arc::clone(&calls);
    let probes = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(move || {
            keychain_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push("keychain");
            Ok(KeychainBackend)
        }),
        file: Box::new(move |_| {
            file_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push("file");
            Ok(FileBackend::new("/nonexistent"))
        }),
    };

    // -- Exec
    let vault = Vault::auto_select(&EnvMap::new(), Path::new(SECRETS_PATH), probes)?;

    // -- Check
    assert!(
        matches!(vault.backend(), VaultBackendKind::Keychain(_)),
        "an available keychain must win the chain"
    );
    let recorded = calls.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        recorded,
        vec!["keychain"],
        "the file probe must not run once the keychain probe succeeds"
    );
    Ok(())
}

#[test]
fn test_vault_probe_auto_chain_no_backend_then_file_ok() -> Result<()> {
    // -- Setup & Fixtures
    // (probes are the fixtures — no real keychain or filesystem is touched)
    let probes = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(|| Err(VaultError::NoBackend)),
        file: Box::new(|_| Ok(FileBackend::new("/nonexistent"))),
    };

    // -- Exec
    let vault = Vault::auto_select(&EnvMap::new(), Path::new(SECRETS_PATH), probes)?;

    // -- Check
    assert!(
        matches!(vault.backend(), VaultBackendKind::File(_)),
        "a missing keychain must fall through to the file backend"
    );
    Ok(())
}

#[test]
fn test_vault_probe_auto_chain_no_backend_then_file_err_falls_back_to_env_only() -> Result<()> {
    // -- Setup & Fixtures
    // (probes are the fixtures — no real keychain or filesystem is touched)
    let probes = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(|| Err(VaultError::NoBackend)),
        file: Box::new(|_| Err(VaultError::NoDataDir)),
    };

    // -- Exec
    let vault = Vault::auto_select(&EnvMap::new(), Path::new(SECRETS_PATH), probes)?;

    // -- Check
    assert!(
        matches!(vault.backend(), VaultBackendKind::EnvOnly(_)),
        "a missing keychain and an unavailable file backend must fall back to env-only"
    );
    Ok(())
}

#[test]
fn test_vault_probe_auto_chain_keychain_locked_is_backend_unavailable() -> Result<()> {
    // -- Setup & Fixtures
    // (probes are the fixtures — no real keychain or filesystem is touched)
    let probes = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(|| Err(VaultError::Keychain("locked".to_string()))),
        file: Box::new(|_| Ok(FileBackend::new("/nonexistent"))),
    };

    // -- Exec
    let result = Vault::auto_select(&EnvMap::new(), Path::new(SECRETS_PATH), probes);

    // -- Check
    let error = result
        .err()
        .ok_or("a locked keychain must abort the chain")?;
    assert!(
        matches!(&error, VaultError::BackendUnavailable(msg) if msg.contains("Keychain error: locked")),
        "the keychain error must be carried into BackendUnavailable, got: {error:?}"
    );
    Ok(())
}

#[test]
fn test_vault_probe_auto_select_file_choice_ok_and_err() -> Result<()> {
    // -- Setup & Fixtures
    // (probes are the fixtures — no real keychain or filesystem is touched)
    let env = EnvMap::from([("AGENT_VAULT_BACKEND".to_string(), "file".to_string())]);
    let available = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(|| Err(VaultError::NoBackend)),
        file: Box::new(|_| Ok(FileBackend::new("/nonexistent"))),
    };
    let unavailable = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(|| Err(VaultError::NoBackend)),
        file: Box::new(|_| Err(VaultError::NoDataDir)),
    };

    // -- Exec
    let available = Vault::auto_select(&env, Path::new(SECRETS_PATH), available)?;
    let unavailable = Vault::auto_select(&env, Path::new(SECRETS_PATH), unavailable)?;

    // -- Check
    assert!(
        matches!(available.backend(), VaultBackendKind::File(_)),
        "an Ok file probe must select the file backend"
    );
    assert!(
        matches!(unavailable.backend(), VaultBackendKind::EnvOnly(_)),
        "an Err file probe must fall back to env-only"
    );
    Ok(())
}

#[test]
fn test_vault_probe_auto_select_env_only_choice_skips_probes() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::from([("AGENT_VAULT_BACKEND".to_string(), "env".to_string())]);
    let calls = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let keychain_calls = Arc::clone(&calls);
    let file_calls = Arc::clone(&calls);
    let probes = VaultProbes {
        keychain_deadline: PROBE_DEADLINE,
        keychain: Box::new(move || {
            keychain_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push("keychain");
            Ok(KeychainBackend)
        }),
        file: Box::new(move |_| {
            file_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push("file");
            Ok(FileBackend::new("/nonexistent"))
        }),
    };

    // -- Exec
    let vault = Vault::auto_select(&env, Path::new(SECRETS_PATH), probes)?;

    // -- Check
    assert!(
        matches!(vault.backend(), VaultBackendKind::EnvOnly(_)),
        "the env-only choice must select the env-only backend"
    );
    let recorded = calls.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert!(
        recorded.is_empty(),
        "no probe may run for the env-only choice, got: {recorded:?}"
    );
    Ok(())
}

// endregion: --- Tests

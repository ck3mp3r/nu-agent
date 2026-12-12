//! Backend selection and auto-detection tests.

use crate::config::file_backend::FileBackend;
use crate::utils::env_map::EnvMap;

use super::{
    BackendChoice, BackendKind, EnvOnlyBackend, Vault, VaultBackend, VaultBackendKind, VaultError,
    VaultProbes, backend_choice,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[test]
fn test_vault_env_only_constructs_env_only_backend() -> Result<()> {
    // -- Setup & Fixtures
    // (no fixtures required — the constructor takes no arguments)

    // -- Exec
    let vault = Vault::env_only();

    // -- Check
    assert!(
        matches!(vault.backend(), VaultBackendKind::EnvOnly(_)),
        "env_only() should select the EnvOnly backend"
    );
    Ok(())
}

#[test]
fn test_vault_new_uses_given_backend() -> Result<()> {
    // -- Setup & Fixtures
    let backend = VaultBackendKind::EnvOnly(EnvOnlyBackend);

    // -- Exec
    let vault = Vault::new(backend);

    // -- Check
    assert!(
        matches!(vault.backend(), VaultBackendKind::EnvOnly(_)),
        "new() should keep the backend it was given"
    );
    Ok(())
}

#[test]
fn test_vault_auto_select_env_selects_env_only() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::from([("AGENT_VAULT_BACKEND".to_string(), "env".to_string())]);

    // -- Exec
    let vault = Vault::auto_select(
        &env,
        std::path::Path::new("/nonexistent/secrets.json"),
        VaultProbes::default(),
    )
    .map_err(|e| format!("env choice must not probe: {e}"))?;

    // -- Check
    assert_eq!(
        vault.backend().kind(),
        BackendKind::EnvOnly,
        "AGENT_VAULT_BACKEND=env must select the env-only backend without probing"
    );
    Ok(())
}

#[test]
fn test_vault_backend_choice_unset_selects_auto() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::new();

    // -- Exec
    let choice = backend_choice(&env);

    // -- Check
    assert_eq!(
        choice,
        BackendChoice::Auto,
        "an unset AGENT_VAULT_BACKEND must keep the auto chain"
    );
    Ok(())
}

#[test]
fn test_vault_backend_choice_unknown_selects_auto() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::from([("AGENT_VAULT_BACKEND".to_string(), "bogus".to_string())]);

    // -- Exec
    let choice = backend_choice(&env);

    // -- Check
    assert_eq!(
        choice,
        BackendChoice::Auto,
        "an unknown AGENT_VAULT_BACKEND value must fall back to the auto chain"
    );
    Ok(())
}

#[test]
fn test_vault_backend_choice_ignores_the_test_runner_variable() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::from([("NEXTEST".to_string(), "1".to_string())]);

    // -- Exec
    let choice = backend_choice(&env);

    // -- Check
    assert_eq!(
        choice,
        BackendChoice::Auto,
        "the runner variable NEXTEST must not change the backend choice: with an unset \
         AGENT_VAULT_BACKEND the auto chain stands"
    );
    Ok(())
}

#[test]
fn test_vault_backend_choice_maps_each_value() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("env", BackendChoice::EnvOnly),
        ("file", BackendChoice::File),
        ("keychain", BackendChoice::Auto),
        ("auto", BackendChoice::Auto),
        ("bogus", BackendChoice::Auto),
    ];

    // -- Exec & Check
    for (value, expected) in cases {
        let env = EnvMap::from([("AGENT_VAULT_BACKEND".to_string(), value.to_string())]);
        let choice = backend_choice(&env);
        assert_eq!(
            choice, expected,
            "AGENT_VAULT_BACKEND={value} must map to {expected:?}"
        );
    }
    Ok(())
}

/// Canary for the harness-provided selector.
///
/// The `vault-env` setup script in `.config/nextest.toml` writes
/// `AGENT_VAULT_BACKEND=env` into every test process nextest spawns, so the
/// real process environment selects the env-only backend and no test probes
/// the OS keychain. Nextest marks its test processes with `NEXTEST=1`; under
/// that marker an unset variable fails this test, because a silent skip would
/// leave the no-keychain-probe invariant unguarded. A bare `cargo test` run
/// carries no marker, and there a missing variable is a documented
/// precondition: the check steps aside.
#[test]
fn test_vault_auto_select_uses_the_harness_env_var() -> Result<()> {
    // -- Setup & Fixtures
    let nextest_run = std::env::var_os("NEXTEST").is_some();
    let Some(value) = std::env::var_os("AGENT_VAULT_BACKEND") else {
        assert!(
            !nextest_run,
            "the nextest harness must supply AGENT_VAULT_BACKEND=env to every test process \
             (setup script `vault-env` in .config/nextest.toml); an unset variable would let \
             every vault test probe the OS keychain"
        );
        return Ok(());
    };

    // -- Exec
    let vault = Vault::auto_select(
        &crate::utils::env_map::process_env(),
        std::path::Path::new("/nonexistent/secrets.json"),
        VaultProbes::default(),
    )
    .map_err(|e| format!("auto_select must not probe: {e}"))?;

    // -- Check
    assert_eq!(
        value.to_str(),
        Some("env"),
        "the harness must supply AGENT_VAULT_BACKEND=env to every test process"
    );
    assert_eq!(
        vault.backend().kind(),
        BackendKind::EnvOnly,
        "AGENT_VAULT_BACKEND=env must select the env-only backend without probing the keychain"
    );
    Ok(())
}

#[test]
fn test_vault_auto_chain_bounds_a_parked_keychain_probe() -> Result<()> {
    // -- Setup & Fixtures
    // (the probes are the fixtures — the keychain probe never returns)
    let deadline = std::time::Duration::from_millis(150);
    let probes = VaultProbes {
        keychain_deadline: deadline,
        keychain: Box::new(|| {
            loop {
                std::thread::park();
            }
        }),
        file: Box::new(|_| Ok(FileBackend::new("/nonexistent"))),
    };

    // -- Exec
    let result = Vault::auto_select(
        &EnvMap::new(),
        std::path::Path::new("/nonexistent/secrets.json"),
        probes,
    );

    // -- Check
    let error = result
        .err()
        .ok_or("a parked keychain probe must not block the selection")?;
    let VaultError::BackendUnavailable(message) = &error else {
        return Err(
            format!("a parked probe must degrade to BackendUnavailable, got: {error:?}").into(),
        );
    };
    assert!(
        message.contains("did not respond within 150ms"),
        "the message must name the timeout, got: {message}"
    );
    assert!(
        message.contains("AGENT_VAULT_BACKEND=env|file"),
        "the message must name the escape, got: {message}"
    );
    Ok(())
}

// endregion: --- Tests

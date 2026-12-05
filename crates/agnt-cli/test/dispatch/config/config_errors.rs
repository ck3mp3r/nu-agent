use super::*;

use super::config_support_test::Result;

use agnt_runtime::config::ConfigLoadError;
use agnt_runtime::config::StoreTypeConfig;
use agnt_runtime::config::toml_config::TomlConfigError;
use agnt_runtime::config::vault::VaultError;

#[test]
fn test_dispatch_config_map_config_load_error_messages() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(ConfigLoadError, &str)> = vec![
        (
            ConfigLoadError::NotFound(std::path::PathBuf::from("/tmp/config.toml")),
            "No configuration found",
        ),
        (
            ConfigLoadError::Toml(TomlConfigError::InvalidApiKey("bad key".to_string())),
            "Failed to load config.toml: bad key",
        ),
        (
            ConfigLoadError::UnknownRole("heavy".to_string()),
            "Unknown model role: 'heavy'",
        ),
        (ConfigLoadError::NoDefaultModel, "No model configured"),
        (
            ConfigLoadError::Resolve("boom".to_string()),
            "Failed to resolve model: boom",
        ),
        (
            ConfigLoadError::Vault(VaultError::NoBackend),
            "No vault backend available",
        ),
    ];

    // -- Exec & Check
    for (err, needle) in cases {
        let mapped = map_config_load_error(err);
        assert!(mapped.to_string().contains(needle), "needle={needle}");
    }
    Ok(())
}

#[test]
fn test_dispatch_config_session_store_type_from_config_load_invalid_api_key() -> Result<()> {
    // -- Setup & Fixtures
    let loaded = Err(TomlConfigError::InvalidApiKey("bad key".to_string()));

    // -- Exec
    let store_type = session_store_type_from_config_load(loaded);

    // -- Check
    assert_eq!(store_type, None);
    Ok(())
}

#[test]
fn test_dispatch_config_session_store_type_from_config_load_io_error() -> Result<()> {
    // -- Setup & Fixtures
    let loaded = Err(TomlConfigError::Io(std::io::Error::other("disk on fire")));

    // -- Exec
    let store_type = session_store_type_from_config_load(loaded);

    // -- Check
    assert_eq!(store_type, None);
    Ok(())
}

#[test]
fn test_dispatch_config_session_store_type_from_config_load_with_store() -> Result<()> {
    // -- Setup & Fixtures
    let loaded = Ok(PluginConfig {
        session_store: Some(StoreTypeConfig {
            store_type: StoreType::Memory,
        }),
        ..Default::default()
    });

    // -- Exec
    let store_type = session_store_type_from_config_load(loaded);

    // -- Check
    assert_eq!(store_type, Some(StoreType::Memory));
    Ok(())
}

#[test]
fn test_dispatch_config_session_store_type_from_config_load_default() -> Result<()> {
    // -- Setup & Fixtures
    let loaded = Ok(PluginConfig::default());

    // -- Exec
    let store_type = session_store_type_from_config_load(loaded);

    // -- Check
    assert_eq!(store_type, None);
    Ok(())
}

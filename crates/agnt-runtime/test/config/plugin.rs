//! The `[plugins]` table: parsing, and the directory it resolves to.

use std::path::Path;

use crate::config::PluginConfig;
use crate::config::plugin::PluginsConfig;
use crate::config::toml_config::TomlConfigError;

use crate::config::test::support::load_config;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The config directory every resolution test resolves against.
const CONFIG_DIR: &str = "/etc/nu-agent";

#[test]
fn test_config_plugin_parses_the_table() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        r#"
[plugins]
path = "my-plugins"
exec_timeout = 2500
"#,
    )?;

    // -- Exec
    let config = load_config(&path)?;

    // -- Check
    assert_eq!(config.plugins.path.as_deref(), Some("my-plugins"));
    assert_eq!(config.plugins.exec_timeout, Some(2500));
    Ok(())
}

#[test]
fn test_config_plugin_absent_table_sets_no_override() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "theme = \"dracula\"\n")?;

    // -- Exec
    let config = load_config(&path)?;

    // -- Check
    assert_eq!(
        config.plugins,
        PluginsConfig::default(),
        "a config with no [plugins] table must leave both keys unset"
    );
    Ok(())
}

#[test]
fn test_config_plugin_rejects_an_unknown_key() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "[plugins]\nexec_timeout_ms = 2500\n")?;

    // -- Exec
    let error = match load_config(&path) {
        Ok(_) => return Err("an unknown [plugins] key must not load".into()),
        Err(error) => error,
    };

    // -- Check
    assert!(
        matches!(error, TomlConfigError::Parse(_)),
        "an unknown key must fail the parse, not sit there setting nothing: {error}"
    );
    assert!(
        error.to_string().contains("exec_timeout_ms"),
        "the message must name the key: {error}"
    );
    Ok(())
}

#[test]
fn test_config_plugin_rejects_the_retired_entry_array() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "[[plugins]]\nname = \"word-count\"\nscript = \"word-count.nu\"\n",
    )?;

    // -- Exec
    let error = match load_config(&path) {
        Ok(_) => return Err("the retired [[plugins]] array must not load".into()),
        Err(error) => error,
    };

    // -- Check
    assert!(
        matches!(error, TomlConfigError::Parse(_)),
        "a stray array must fail the parse, not silently load nothing: {error}"
    );
    assert!(
        error.to_string().contains("plugins"),
        "the message must name the table the array collided with: {error}"
    );
    Ok(())
}

#[test]
fn test_config_plugin_resolves_a_relative_path_against_the_config_dir() -> Result<()> {
    // -- Setup & Fixtures
    let config: PluginConfig = toml::from_str(
        r#"
[plugins]
path = "my-plugins"
"#,
    )?;

    // -- Exec
    let dir = config.plugins.resolve_dir(Path::new(CONFIG_DIR), None);

    // -- Check
    assert_eq!(
        dir,
        Path::new(CONFIG_DIR).join("my-plugins"),
        "a relative path joins the config directory"
    );
    Ok(())
}

#[test]
fn test_config_plugin_keeps_an_absolute_path() -> Result<()> {
    // -- Setup & Fixtures
    let config: PluginConfig = toml::from_str(
        r#"
[plugins]
path = "/opt/nu-agent/plugins"
"#,
    )?;

    // -- Exec
    let dir = config.plugins.resolve_dir(Path::new(CONFIG_DIR), None);

    // -- Check
    assert_eq!(dir, Path::new("/opt/nu-agent/plugins"));
    Ok(())
}

#[test]
fn test_config_plugin_defaults_to_the_config_dirs_plugins_directory() -> Result<()> {
    // -- Setup & Fixtures
    let config = PluginConfig::default();

    // -- Exec
    let dir = config.plugins.resolve_dir(Path::new(CONFIG_DIR), None);

    // -- Check
    assert_eq!(
        dir,
        Path::new(CONFIG_DIR).join("plugins"),
        "no path anywhere defaults to the config directory's own plugins directory"
    );
    Ok(())
}

#[test]
fn test_config_plugin_override_outranks_the_declared_path() -> Result<()> {
    // -- Setup & Fixtures
    let config: PluginConfig = toml::from_str(
        r#"
[plugins]
path = "my-plugins"
"#,
    )?;

    // -- Exec
    let dir = config
        .plugins
        .resolve_dir(Path::new(CONFIG_DIR), Some("from-flag"));

    // -- Check
    assert_eq!(
        dir,
        Path::new(CONFIG_DIR).join("from-flag"),
        "the flag or environment override must outrank the declared path"
    );
    Ok(())
}

#[test]
fn test_config_plugin_empty_paths_leave_the_default() -> Result<()> {
    // -- Setup & Fixtures
    let config: PluginConfig = toml::from_str(
        r#"
[plugins]
path = ""
"#,
    )?;

    // -- Exec
    let from_file = config.plugins.resolve_dir(Path::new(CONFIG_DIR), None);
    let from_override = config.plugins.resolve_dir(Path::new(CONFIG_DIR), Some(""));

    // -- Check
    let expected = Path::new(CONFIG_DIR).join("plugins");
    assert_eq!(
        from_file, expected,
        "an empty path names no directory, so the default stands"
    );
    assert_eq!(
        from_override, expected,
        "an empty override names no directory, so the default stands"
    );
    Ok(())
}

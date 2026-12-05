use super::*;

use super::config_support_test::{Result, force_env_only_vault, parse_args, write_config};

#[test]
fn test_dispatch_config_resolve_config_from_clap_marks_the_a2a_session() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(
        &dir,
        r#"
[models.default]
model = "ollama/llama3"

[providers.ollama]
base_url = "http://localhost:11434"
"#,
    )?;
    let args = parse_args(&[])?;

    // -- Exec
    let (_config, plugin_config) = resolve_config_from_clap(&args, &config_path, true)?;

    // -- Check
    assert_eq!(plugin_config.a2a_enabled, Some(true));
    Ok(())
}

#[test]
fn test_dispatch_config_resolve_config_from_clap_leaves_the_non_a2a_session_untouched() -> Result<()>
{
    // -- Setup & Fixtures
    force_env_only_vault();
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(
        &dir,
        r#"
[models.default]
model = "ollama/llama3"

[providers.ollama]
base_url = "http://localhost:11434"
"#,
    )?;
    let args = parse_args(&[])?;

    // -- Exec
    let (_config, plugin_config) = resolve_config_from_clap(&args, &config_path, false)?;

    // -- Check
    assert_eq!(plugin_config.a2a_enabled, None);
    Ok(())
}

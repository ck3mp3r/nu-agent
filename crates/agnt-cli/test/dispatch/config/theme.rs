use super::*;

use super::config_support_test::Result;

#[test]
fn test_dispatch_config_theme_flag_takes_precedence() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig {
        theme: Some("catppuccin-latte".to_string()),
        ..PluginConfig::default()
    };

    // -- Exec
    let name = resolve_theme_from_clap(
        Some("catppuccin-frappe"),
        &plugin_config,
        std::path::Path::new("/nonexistent/theme.json"),
    )?;

    // -- Check
    assert_eq!(name, ThemeName::CatppuccinFrappe);
    Ok(())
}

#[test]
fn test_dispatch_config_theme_unknown_flag_errors() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let err = resolve_theme_from_clap(
        Some("solarized"),
        &plugin_config,
        std::path::Path::new("/nonexistent/theme.json"),
    )
    .err()
    .ok_or("should reject unknown theme")?;

    // -- Check
    let message = err.to_string();
    assert!(message.contains("Unknown theme"));
    assert!(message.contains(&valid_theme_values()), "message={message}");
    for name in ThemeName::all() {
        assert!(
            message.contains(name.kebab_name()),
            "the error must list {}: {message}",
            name.kebab_name()
        );
    }
    Ok(())
}

#[test]
fn test_dispatch_config_theme_from_config() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig {
        theme: Some("catppuccin-macchiato".to_string()),
        ..PluginConfig::default()
    };

    // -- Exec
    let name = resolve_theme_from_clap(
        None,
        &plugin_config,
        std::path::Path::new("/nonexistent/theme.json"),
    )?;

    // -- Check
    assert_eq!(name, ThemeName::CatppuccinMacchiato);
    Ok(())
}

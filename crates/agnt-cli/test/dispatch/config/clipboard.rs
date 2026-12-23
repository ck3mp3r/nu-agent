//! The clipboard backend resolution: the `--clipboard` flag over the
//! `clipboard_mode` config key over the environment's own choice.

use super::*;

use super::config_support_test::Result;

#[test]
fn test_dispatch_config_clipboard_flag_takes_precedence() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig {
        clipboard_mode: Some("osc52".to_string()),
        ..PluginConfig::default()
    };

    // -- Exec
    let ui = UiArgs {
        theme: None,
        clipboard: Some("native".to_string()),
    };
    let mode = ui.clipboard_mode(&plugin_config)?;

    // -- Check
    assert_eq!(mode, ClipboardMode::Native);
    Ok(())
}

#[test]
fn test_dispatch_config_clipboard_from_config() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig {
        clipboard_mode: Some("osc52".to_string()),
        ..PluginConfig::default()
    };

    // -- Exec
    let ui = UiArgs {
        theme: None,
        clipboard: None,
    };
    let mode = ui.clipboard_mode(&plugin_config)?;

    // -- Check
    assert_eq!(mode, ClipboardMode::Osc52);
    Ok(())
}

#[test]
fn test_dispatch_config_clipboard_defaults_to_auto() -> Result<()> {
    // -- Setup & Fixtures: neither the flag nor the config key names a backend.
    let plugin_config = PluginConfig::default();

    // -- Exec
    let ui = UiArgs {
        theme: None,
        clipboard: None,
    };
    let mode = ui.clipboard_mode(&plugin_config)?;

    // -- Check
    assert_eq!(mode, ClipboardMode::Auto);
    Ok(())
}

#[test]
fn test_dispatch_config_clipboard_unknown_flag_errors() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();
    let ui = UiArgs {
        theme: None,
        clipboard: Some("system".to_string()),
    };

    // -- Exec
    let err = ui
        .clipboard_mode(&plugin_config)
        .err()
        .ok_or("should reject an unknown clipboard mode")?;

    // -- Check
    let message = err.to_string();
    assert!(message.contains("Unknown clipboard mode"), "{message}");
    assert!(message.contains(&valid_clipboard_values()), "{message}");
    for mode in ClipboardMode::all() {
        assert!(
            message.contains(mode.as_name()),
            "the error must list {}: {message}",
            mode.as_name()
        );
    }
    Ok(())
}

#[test]
fn test_dispatch_config_clipboard_unknown_config_value_falls_back_to_auto() -> Result<()> {
    // -- Setup & Fixtures: an unknown value in config.toml, no flag.
    let plugin_config = PluginConfig {
        clipboard_mode: Some("system".to_string()),
        ..PluginConfig::default()
    };
    let ui = UiArgs {
        theme: None,
        clipboard: None,
    };

    // -- Exec
    let mode = ui.clipboard_mode(&plugin_config)?;

    // -- Check
    assert_eq!(mode, ClipboardMode::Auto);
    Ok(())
}

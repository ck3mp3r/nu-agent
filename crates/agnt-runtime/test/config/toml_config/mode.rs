//! `mode` key parsing.

use super::*;

use crate::conversation::mode_logic::AgentMode;

// region:    --- Tests

/// WHEN config.toml names a mode, THEN the key parses into the runtime's mode.
#[test]
fn load_parses_every_mode_value() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("tui", AgentMode::Tui),
        ("tty", AgentMode::Tty),
        ("headless", AgentMode::Headless),
    ];

    // -- Exec & Check
    for (value, expected) in cases {
        with_xdg_config_home(|dir| {
            let config_path = write_config(dir, &format!("mode = \"{value}\""))?;

            let config =
                load_config(&config_path).map_err(|e| format!("load should succeed: {e:?}"))?;
            assert_eq!(config.mode, Some(expected), "mode = {value}");
            Ok(())
        })?;
    }
    Ok(())
}

/// WHEN config.toml carries no `mode` key, THEN the field stays `None`.
#[test]
fn load_leaves_mode_unset_without_the_key() -> Result<()> {
    // -- Fixtures & Exec
    with_xdg_config_home(|dir| {
        let config_path = write_config(dir, "theme = \"catppuccin-latte\"")?;

        let config =
            load_config(&config_path).map_err(|e| format!("load should succeed: {e:?}"))?;

        // -- Check
        assert_eq!(config.mode, None);
        Ok(())
    })
}

/// WHEN config.toml holds a value no mode answers to, THEN the load fails with
/// an error naming the key and the legal values.
#[test]
fn load_rejects_an_unknown_mode_value() -> Result<()> {
    // -- Fixtures
    with_xdg_config_home(|dir| {
        let config_path = write_config(dir, "mode = \"bogus\"")?;

        // -- Exec
        let err = load_config(&config_path)
            .err()
            .ok_or("an unknown mode value must be refused")?;

        // -- Check
        let message = err.to_string();
        assert!(
            message.contains("mode") && message.contains("tui, tty, headless"),
            "the error must name the key and the legal values: {message}"
        );
        Ok(())
    })
}

// endregion: --- Tests

//! `clipboard_mode` key parsing.

use super::*;

#[test]
fn load_parses_clipboard_mode_key() -> Result<()> {
    with_xdg_config_home(|dir| {
        let config_path = write_config(dir, "clipboard_mode = \"osc52\"")?;

        let config =
            load_config(&config_path).map_err(|e| format!("load should succeed: {e:?}"))?;
        assert_eq!(config.clipboard_mode.as_deref(), Some("osc52"));
        Ok(())
    })
}

#[test]
fn load_keeps_invalid_clipboard_mode_raw() -> Result<()> {
    with_xdg_config_home(|dir| {
        let config_path = write_config(dir, "clipboard_mode = \"system\"")?;

        let config =
            load_config(&config_path).map_err(|e| format!("load should succeed: {e:?}"))?;
        assert_eq!(config.clipboard_mode.as_deref(), Some("system"));
        Ok(())
    })
}

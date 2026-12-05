use super::*;

use super::config_support_test::{Result, parse_args};

use agnt_runtime::utils::env_map::EnvMap;

#[test]
fn test_dispatch_config_apply_cli_flags_overrides_all_fields() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[
        "--api-key",
        "sk-test",
        "--base-url",
        "https://example.test/v1",
        "--temperature",
        "0.7",
        "--max-context-tokens",
        "128000",
        "--max-output-tokens",
        "4096",
        "--max-turns",
        "12",
        "--repetition-guard",
        "off",
    ])?;
    let mut config = Config::default();

    // -- Exec
    apply_cli_flags_from_clap(&mut config, &args);

    // -- Check
    assert_eq!(config.api_key.as_deref(), Some("sk-test"));
    assert_eq!(config.base_url.as_deref(), Some("https://example.test/v1"));
    assert_eq!(config.temperature, Some(0.7));
    assert_eq!(config.max_context_tokens, Some(128_000));
    assert_eq!(config.max_output_tokens, Some(4096));
    assert_eq!(config.max_tool_turns, Some(12));
    assert_eq!(config.repetition_guard, Some(false));
    Ok(())
}

#[test]
fn test_dispatch_config_apply_cli_flags_absent_leaves_config_untouched() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;
    let mut config = Config {
        api_key: Some("existing".to_string()),
        temperature: Some(0.1),
        max_tool_turns: Some(3),
        ..Config::default()
    };

    // -- Exec
    apply_cli_flags_from_clap(&mut config, &args);

    // -- Check
    assert_eq!(config.api_key.as_deref(), Some("existing"));
    assert_eq!(config.temperature, Some(0.1));
    assert_eq!(config.max_tool_turns, Some(3));
    assert_eq!(config.base_url, None);
    Ok(())
}

#[test]
fn test_dispatch_config_repetition_guard_values() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [("on", Some(true)), ("off", Some(false)), ("bogus", None)];

    // -- Exec & Check
    for (value, expected) in cases {
        let args = parse_args(&["--repetition-guard", value])?;
        let mut config = Config {
            repetition_guard: Some(true),
            ..Config::default()
        };
        apply_cli_flags_from_clap(&mut config, &args);
        assert_eq!(config.repetition_guard, expected, "value={value}");
    }
    Ok(())
}

#[test]
fn test_dispatch_config_plugin_path_flag_reaches_the_config() -> Result<()> {
    // -- Setup & Fixtures
    let mut config = Config::default();

    // -- Exec
    let args = parse_args(&["--plugin-path", "/opt/nu-agent/plugins"])?;
    apply_cli_flags_from_clap(&mut config, &args);

    // -- Check
    assert_eq!(args.plugin_path.as_deref(), Some("/opt/nu-agent/plugins"));
    assert_eq!(config.plugin_path.as_deref(), Some("/opt/nu-agent/plugins"));
    Ok(())
}

#[test]
fn test_dispatch_config_plugin_path_flag_wins_over_the_env_level() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::from([("AGENT_PLUGIN_PATH".to_string(), "/from/env".to_string())]);
    let mut config = Config::from_env(&env, "openai", "gpt-4");
    assert_eq!(
        config.plugin_path.as_deref(),
        Some("/from/env"),
        "the env level must reach plugin_path before the flag is applied"
    );
    let args = parse_args(&["--plugin-path", "/from/flag"])?;

    // -- Exec
    apply_cli_flags_from_clap(&mut config, &args);

    // -- Check
    assert_eq!(
        config.plugin_path.as_deref(),
        Some("/from/flag"),
        "the flag is applied last, so it must outrank AGENT_PLUGIN_PATH"
    );
    Ok(())
}

#[test]
fn test_dispatch_config_plugin_path_absent_leaves_the_config_untouched() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;
    let mut config = Config {
        plugin_path: Some("/from/env".to_string()),
        ..Config::default()
    };

    // -- Exec
    apply_cli_flags_from_clap(&mut config, &args);

    // -- Check
    assert_eq!(config.plugin_path.as_deref(), Some("/from/env"));
    Ok(())
}

#[test]
fn test_dispatch_config_max_context_tokens_overflow_is_ignored() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&["--max-context-tokens", "4294967296"])?;
    let mut config = Config::default();

    // -- Exec
    apply_cli_flags_from_clap(&mut config, &args);

    // -- Check
    assert_eq!(config.max_context_tokens, None);
    Ok(())
}

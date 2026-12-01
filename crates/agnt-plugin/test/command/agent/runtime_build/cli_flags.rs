//! CLI flag application tests for `runtime_build`.

use super::*;

// ── apply_cli_flags max_output_tokens tests ────────────────────────────────

#[test]
fn apply_cli_flags_max_output_tokens_sets_config() {
    let mut config = Config::default();
    let call = call_with_flags(vec![("max-output-tokens", Some(Value::test_int(4096)))]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.max_output_tokens, Some(4096));
}

#[test]
fn apply_cli_flags_max_output_tokens_absent_leaves_none() {
    let mut config = Config::default();
    let call = call_with_flags(vec![]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.max_output_tokens, None);
}

#[test]
fn apply_cli_flags_repetition_guard_off_sets_false() {
    let mut config = Config::default();
    let call = call_with_flags(vec![("repetition-guard", Some(Value::test_string("off")))]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.repetition_guard, Some(false));
}

#[test]
fn apply_cli_flags_repetition_guard_on_sets_true() {
    let mut config = Config::default();
    let call = call_with_flags(vec![("repetition-guard", Some(Value::test_string("on")))]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.repetition_guard, Some(true));
}

#[test]
fn apply_cli_flags_repetition_guard_absent_leaves_none() {
    let mut config = Config::default();
    let call = call_with_flags(vec![]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.repetition_guard, None);
}

// ── apply_cli_flags on_prompt_budget_tokens tests ───────────────────────────

#[test]
fn apply_cli_flags_on_prompt_budget_tokens_sets_config() {
    let mut config = Config::default();
    let call = call_with_flags(vec![(
        "on-prompt-budget-tokens",
        Some(Value::test_int(4096)),
    )]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.on_prompt_budget_tokens, Some(4096));
}

#[test]
fn apply_cli_flags_on_prompt_budget_tokens_absent_leaves_none() {
    let mut config = Config::default();
    let call = call_with_flags(vec![]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.on_prompt_budget_tokens, None);
}

#[test]
fn apply_cli_flags_on_prompt_budget_tokens_overwrites_a_loaded_value() {
    let mut config = Config {
        on_prompt_budget_tokens: Some(512),
        ..Config::default()
    };
    let call = call_with_flags(vec![(
        "on-prompt-budget-tokens",
        Some(Value::test_int(1000)),
    )]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.on_prompt_budget_tokens, Some(1000));
}

// ── apply_cli_flags plugin_path tests ──────────────────────────────────────

#[test]
fn apply_cli_flags_plugin_path_sets_config() {
    let mut config = Config::default();
    let call = call_with_flags(vec![(
        "plugin-path",
        Some(Value::test_string("/opt/nu-agent/plugins")),
    )]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.plugin_path.as_deref(), Some("/opt/nu-agent/plugins"));
}

#[test]
fn apply_cli_flags_plugin_path_absent_leaves_none() {
    let mut config = Config::default();
    let call = call_with_flags(vec![]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(config.plugin_path, None);
}

#[test]
fn apply_cli_flags_plugin_path_overwrites_the_env_level() {
    let mut config = Config {
        plugin_path: Some("/from/env".to_string()),
        ..Config::default()
    };
    let call = call_with_flags(vec![(
        "plugin-path",
        Some(Value::test_string("/from/flag")),
    )]);

    super::apply_cli_flags(&mut config, &call);

    assert_eq!(
        config.plugin_path.as_deref(),
        Some("/from/flag"),
        "the flag is applied last, so it must outrank the environment level"
    );
}

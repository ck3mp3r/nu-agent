use super::*;
use agnt_runtime::utils::env_map::EnvMap;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The top-level keys the seed shows commented out.
const SEEDED_TOP_LEVEL: [&str; 7] = [
    "mode",
    "theme",
    "clipboard_mode",
    "highlight_languages",
    "a2a_enabled",
    "on_prompt_budget_tokens",
    "cmd_timeout_secs",
];

/// The tables the seed shows commented out: the header and the keys it holds.
const SEEDED_TABLES: [(&str, &[&str]); 4] = [
    (
        "[compaction]",
        &["enabled", "reserve_tokens", "keep_recent_tokens"],
    ),
    (
        "[agents]",
        &["planner_enabled", "maker_enabled", "default", "fallback"],
    ),
    ("[session_store]", &["store_type"]),
    ("[plugins]", &["path", "exec_timeout"]),
];

/// The seed's key and table lines of `content`, as TOML: every other line is a
/// comment, so the document holds exactly what a user who uncomments the seed
/// gets.
fn seeded_toml(content: &str) -> String {
    let mut toml = String::new();
    for line in content.lines() {
        let Some(body) = line.strip_prefix("# ") else {
            continue;
        };
        let header = SEEDED_TABLES
            .iter()
            .any(|(header, _)| body.starts_with(header));
        let top_level = SEEDED_TOP_LEVEL
            .iter()
            .any(|key| body.starts_with(&format!("{key} =")));
        let nested = SEEDED_TABLES
            .iter()
            .any(|(_, keys)| keys.iter().any(|key| body.starts_with(&format!("{key} ="))));
        if header || top_level || nested {
            toml.push_str(body);
            toml.push('\n');
        }
    }
    toml
}

#[test]
fn generate_config_content_has_header() {
    let content = generate_config_content();
    assert!(content.contains("# nu-agent configuration"));
    assert!(content.contains("agent config init"));
}

#[test]
fn generate_config_content_has_templates() {
    let content = generate_config_content();
    assert!(
        content.contains("store:openai"),
        "should have OpenAI template"
    );
    assert!(
        content.contains("store:anthropic"),
        "should have Anthropic template"
    );
    assert!(
        content.contains("ollama-cloud"),
        "should have Ollama Cloud template"
    );
    assert!(
        content.contains("github-copilot"),
        "should have Copilot template"
    );
    assert!(
        content.contains("catalog = \"openai\""),
        "should document the catalog field"
    );
}

#[test]
fn generate_config_content_has_no_raw_api_keys() {
    let content = generate_config_content();
    assert!(!content.contains("sk-"), "should not have raw API keys");
}

#[test]
fn generate_config_content_with_env_vars_has_active_model() {
    let env = EnvMap::from([
        ("AGENT_PROVIDER".to_string(), "openai".to_string()),
        ("AGENT_MODEL".to_string(), "gpt-4o".to_string()),
    ]);
    let content = generate_config_content_with(&env);
    assert!(content.contains("[models.default]"));
    assert!(content.contains("model = \"openai/gpt-4o\""));
}

#[test]
fn command_name_is_agent_config_init() {
    let command = AgentConfigInit;
    assert_eq!(SimplePluginCommand::name(&command), "agent config init");
}

#[test]
fn command_has_force_flag() {
    let command = AgentConfigInit;
    let sig = SimplePluginCommand::signature(&command);
    let force_flag = sig.named.iter().find(|f| f.long == "force");
    assert!(force_flag.is_some(), "Missing --force switch");
}

/// WHEN the config is generated, THEN the seed SHALL show every parser key
/// commented out, at the scope the parser reads it in.
#[test]
fn generate_config_content_seeds_every_parser_key() -> Result<()> {
    // -- Setup & Fixtures
    let content = generate_config_content();

    // -- Exec
    let doc: toml::Value = toml::from_str(&seeded_toml(&content))?;

    // -- Check: the top-level keys land at the root, the tables in their own block.
    for key in SEEDED_TOP_LEVEL {
        assert!(
            content.contains(&format!("# {key} = ")),
            "the seed must show {key} commented out"
        );
        assert!(
            doc.get(key).is_some(),
            "{key} must sit at the top level of the file, got: {doc}"
        );
    }
    for (header, keys) in SEEDED_TABLES {
        let table = header.trim_matches(['[', ']']);
        assert!(
            content.contains(&format!("# {header}")),
            "the seed must show {header} commented out"
        );
        let block = doc
            .get(table)
            .ok_or(format!("{header} must parse as its own table"))?;
        for key in keys {
            assert!(
                block.get(key).is_some(),
                "{header} must carry {key}, got: {block}"
            );
        }
    }
    Ok(())
}

/// WHEN the active model is filled in from the environment, THEN the seed SHALL
/// keep its new blocks commented out and the model block active.
#[test]
fn generate_config_content_keeps_the_seed_commented_beside_an_active_model() -> Result<()> {
    // -- Setup & Fixtures
    let env = EnvMap::from([
        ("AGENT_PROVIDER".to_string(), "openai".to_string()),
        ("AGENT_MODEL".to_string(), "gpt-4o".to_string()),
    ]);

    // -- Exec
    let content = generate_config_content_with(&env);

    // -- Check
    for line in ["[compaction]", "[agents]", "[session_store]", "[plugins]"] {
        assert!(
            content.contains(&format!("# {line}")),
            "{line} must stay commented out"
        );
        assert!(
            !content.contains(&format!("\n{line}")),
            "{line} must not open an active table"
        );
    }
    for key in SEEDED_TOP_LEVEL {
        assert!(
            content.contains(&format!("# {key} = ")),
            "{key} must stay commented out"
        );
        assert!(
            !content.contains(&format!("\n{key} =")),
            "{key} must not be set by the seed"
        );
    }
    assert!(
        content.contains("[models.default]\nmodel = \"openai/gpt-4o\""),
        "the active model block must stay active"
    );
    Ok(())
}

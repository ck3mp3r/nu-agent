use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// === Tests: models_cache reasoning_options ===

/// models.dev lists a reasoning model's levels as `values` of an `effort`
/// entry; the row parses them in listed order.
#[test]
fn test_models_cache_parse_reasoning_options_effort_values() -> Result<()> {
    // -- Setup & Fixtures: google/gemini-4-hydrogen, as the live api.json
    // lists it.
    let json = r#"{
        "google": {
            "id": "google",
            "name": "Google",
            "models": {
                "gemini-4-hydrogen": {
                    "id": "gemini-4-hydrogen",
                    "name": "Gemini 4 Hydrogen",
                    "limit": { "context": 1000000, "output": 65536 },
                    "reasoning_options": [
                        { "type": "effort", "values": ["low", "medium", "high", "xhigh"] }
                    ]
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;

    // -- Check
    let levels = cache
        .get_spec("google", "gemini-4-hydrogen")
        .ok_or("spec should be found")?
        .reasoning_options
        .clone();
    assert_eq!(
        levels,
        vec!["low", "medium", "high", "xhigh"],
        "the effort values must parse in listed order"
    );
    Ok(())
}

/// A row that lists `none` among its effort values keeps it in position:
/// `none` selects reasoning off downstream, so it is not dropped here.
#[test]
fn test_models_cache_parse_reasoning_options_keeps_none() -> Result<()> {
    // -- Setup & Fixtures: the gpt-5.4 shape.
    let json = r#"{
        "openai": {
            "id": "openai",
            "name": "OpenAI",
            "models": {
                "gpt-5.4": {
                    "id": "gpt-5.4",
                    "name": "GPT-5.4",
                    "limit": { "context": 400000, "output": 128000 },
                    "reasoning_options": [
                        { "type": "effort", "values": ["none", "low", "medium", "high", "xhigh"] }
                    ]
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;

    // -- Check
    let levels = cache
        .get_spec("openai", "gpt-5.4")
        .ok_or("spec should be found")?
        .reasoning_options
        .clone();
    assert_eq!(
        levels,
        vec!["none", "low", "medium", "high", "xhigh"],
        "`none` must stay in its listed position, not be filtered out"
    );
    Ok(())
}

/// The kimi-k3 shape lists three level words; all three parse, in order.
#[test]
fn test_models_cache_parse_reasoning_options_kimi_shape() -> Result<()> {
    // -- Setup & Fixtures
    let json = r#"{
        "github-copilot": {
            "id": "github-copilot",
            "name": "GitHub Copilot",
            "models": {
                "kimi-k3": {
                    "id": "kimi-k3",
                    "name": "Kimi K3",
                    "limit": { "context": 256000, "output": 65536 },
                    "reasoning_options": [
                        { "type": "effort", "values": ["low", "high", "max"] }
                    ]
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;

    // -- Check
    let levels = cache
        .get_spec("github-copilot", "kimi-k3")
        .ok_or("spec should be found")?
        .reasoning_options
        .clone();
    assert_eq!(levels, vec!["low", "high", "max"]);
    Ok(())
}

/// `budget_tokens` and `toggle` entries carry no level word, and an empty
/// array carries none either: each row parses to no level list.
#[test]
fn test_models_cache_parse_reasoning_options_without_effort_is_empty() -> Result<()> {
    // -- Setup & Fixtures: three rows, one per no-effort shape.
    let json = r#"{
        "anthropic": {
            "id": "anthropic",
            "name": "Anthropic",
            "models": {
                "budget-only": {
                    "id": "budget-only",
                    "name": "Budget Only",
                    "limit": { "context": 200000, "output": 64000 },
                    "reasoning_options": [
                        { "type": "budget_tokens", "min": 1024, "max": 32768 }
                    ]
                },
                "toggle-only": {
                    "id": "toggle-only",
                    "name": "Toggle Only",
                    "limit": { "context": 200000, "output": 64000 },
                    "reasoning_options": [ { "type": "toggle" } ]
                },
                "empty-array": {
                    "id": "empty-array",
                    "name": "Empty Array",
                    "limit": { "context": 200000, "output": 64000 },
                    "reasoning_options": []
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;

    // -- Check
    for model in ["budget-only", "toggle-only", "empty-array"] {
        let spec = cache
            .get_spec("anthropic", model)
            .ok_or("spec should be found")?;
        assert!(
            spec.reasoning_options.is_empty(),
            "{model} must parse to no level list"
        );
    }
    Ok(())
}

/// Effort values mixed with `budget_tokens` and `toggle` entries still parse
/// their effort values.
#[test]
fn test_models_cache_parse_reasoning_options_mixed_entries() -> Result<()> {
    // -- Setup & Fixtures
    let json = r#"{
        "openai": {
            "id": "openai",
            "name": "OpenAI",
            "models": {
                "gpt-5.4": {
                    "id": "gpt-5.4",
                    "name": "GPT-5.4",
                    "limit": { "context": 400000, "output": 128000 },
                    "reasoning_options": [
                        { "type": "budget_tokens", "min": 1024, "max": 32768 },
                        { "type": "effort", "values": ["low", "high"] },
                        { "type": "toggle" }
                    ]
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;

    // -- Check
    let levels = cache
        .get_spec("openai", "gpt-5.4")
        .ok_or("spec should be found")?
        .reasoning_options
        .clone();
    assert_eq!(
        levels,
        vec!["low", "high"],
        "only the effort entry's values may surface"
    );
    Ok(())
}

/// A row whose `reasoning_options` carries an entry kind this build does not
/// know parses without failing, to no level word — even when the entry carries
/// a `values` list.
#[test]
fn test_models_cache_parse_reasoning_options_unknown_kind_is_empty() -> Result<()> {
    // -- Setup & Fixtures: a kind models.dev does not list today.
    let json = r#"{
        "openai": {
            "id": "openai",
            "name": "OpenAI",
            "models": {
                "gpt-5.4": {
                    "id": "gpt-5.4",
                    "name": "GPT-5.4",
                    "limit": { "context": 400000, "output": 128000 },
                    "reasoning_options": [
                        { "type": "future-thing" },
                        { "type": "future-thing", "values": ["low", "high"] }
                    ]
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;

    // -- Check
    let levels = cache
        .get_spec("openai", "gpt-5.4")
        .ok_or("spec should be found")?
        .reasoning_options
        .clone();
    assert!(
        levels.is_empty(),
        "an unknown entry kind must yield no level word: {levels:?}"
    );
    Ok(())
}

/// A row with no `reasoning_options` key parses to no level list, and a cache
/// this build writes keeps that row free of the key, so old cache files stay
/// readable and unchanged.
#[test]
fn test_models_cache_parse_reasoning_options_absent_is_empty() -> Result<()> {
    // -- Setup & Fixtures
    let json = r#"{
        "openai": {
            "id": "openai",
            "name": "OpenAI",
            "models": {
                "gpt-4": {
                    "id": "gpt-4",
                    "name": "GPT-4",
                    "limit": { "context": 128000, "output": 4096 }
                }
            }
        }
    }"#;

    // -- Exec
    let cache: ModelsCache = serde_json::from_str(json)?;
    let spec = cache
        .get_spec("openai", "gpt-4")
        .ok_or("spec should be found")?;
    let written = serde_json::to_value(spec)?;

    // -- Check
    assert!(
        spec.reasoning_options.is_empty(),
        "a row without the key must parse to no level list"
    );
    assert!(
        written.get("reasoning_options").is_none(),
        "a row with no levels must be written without the key"
    );
    Ok(())
}

/// A rewritten cache row keeps its level words as one `effort` entry: the
/// words round-trip, the row's budget and toggle entries do not — `agent
/// models sync` refetches them.
#[test]
fn test_models_cache_reasoning_options_rewrite_collapses_to_one_effort_entry() -> Result<()> {
    // -- Setup & Fixtures: a mixed-entry row, `none` included.
    let json = r#"{
        "openai": {
            "id": "openai",
            "name": "OpenAI",
            "models": {
                "gpt-5.4": {
                    "id": "gpt-5.4",
                    "name": "GPT-5.4",
                    "limit": { "context": 400000, "output": 128000 },
                    "reasoning_options": [
                        { "type": "budget_tokens", "min": 1024, "max": 32768 },
                        { "type": "effort", "values": ["none", "low", "high"] },
                        { "type": "toggle" }
                    ]
                }
            }
        }
    }"#;
    let spec = serde_json::from_str::<ModelsCache>(json)?
        .get_spec("openai", "gpt-5.4")
        .ok_or("spec should be found")?
        .clone();

    // -- Exec
    let written = serde_json::to_value(&spec)?;

    // -- Check
    assert_eq!(
        spec.reasoning_options,
        vec!["none", "low", "high"],
        "the levels parse in listed order"
    );
    assert_eq!(
        written["reasoning_options"],
        serde_json::json!([{ "type": "effort", "values": ["none", "low", "high"] }]),
        "a rewrite carries exactly one effort entry, and nothing else"
    );
    let restored: ModelSpec = serde_json::from_value(written)?;
    assert_eq!(
        restored.reasoning_options, spec.reasoning_options,
        "the level words round-trip through the rewritten row"
    );
    Ok(())
}

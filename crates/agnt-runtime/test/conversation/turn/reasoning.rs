//! The reasoning delivery: rig's typed option, or the copilot raw key.

use super::*;

use rig::completion::{Effort, Reasoning};

/// WHEN the provider is one of the copilot spellings, THE fork SHALL take the
/// raw-key delivery; every other provider keeps rig's typed option.
#[test]
fn test_reasoning_delivery_fork() {
    // -- Exec & Check
    for provider in ["copilot", "github-copilot", "github_copilot"] {
        assert_eq!(
            ReasoningDelivery::of(provider),
            ReasoningDelivery::AdditionalParams,
            "{provider} is the copilot wire: rig refuses the typed option on it"
        );
    }
    for provider in ["openai", "anthropic", "gemini", "ollama"] {
        assert_eq!(
            ReasoningDelivery::of(provider),
            ReasoningDelivery::TypedOptions,
            "{provider} encodes the typed option itself"
        );
    }
}

/// WHEN the copilot fork carries a selection, THE raw key's value SHALL be the
/// level's wire word, and the word `none` for reasoning off.
#[test]
fn test_reasoning_effort_word() {
    // -- Exec
    let effort = crate::config::types::reasoning_word(&Reasoning::Effort(Effort::XHigh));
    let off = crate::config::types::reasoning_word(&Reasoning::Off);

    // -- Check
    assert_eq!(effort, Some("xhigh"), "the level's own wire word");
    assert_eq!(off, Some("none"), "reasoning off is the word `none`");
}

/// The params carry the word under the raw key the copilot route relays.
#[test]
fn test_reasoning_effort_params_use_the_raw_key() {
    // -- Exec
    let params = ReasoningDelivery::AdditionalParams.additional_params("high");

    // -- Check
    assert_eq!(
        params.get("reasoning_effort"),
        Some(&serde_json::json!("high")),
        "the word rides the raw key alone"
    );
    assert_eq!(params.len(), 1, "the fork adds no other key");
}

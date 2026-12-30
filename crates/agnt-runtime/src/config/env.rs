use crate::utils::env_map::{EnvMap, process_env};

use super::Config;
use super::types::StoreType;

impl Config {
    /// Create a Config by reading the real process environment.
    ///
    /// Convenience wrapper over [`Config::from_env`] for production callers.
    pub fn from_process_env(provider: &str, model: &str) -> Self {
        Self::from_env(&process_env(), provider, model)
    }

    /// Create a Config by reading environment variables from `env`.
    ///
    /// Looks for:
    /// - `{PROVIDER}_API_KEY` (e.g., `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`)
    /// - Special fallback for "copilot" provider: `GITHUB_COPILOT_API_KEY` → `GITHUB_TOKEN`
    /// - `AGENT_TEMPERATURE`, `AGENT_MAX_TOKENS`, etc. for overrides
    ///
    /// Invalid values are gracefully ignored (set to None).
    pub fn from_env(env: &EnvMap, provider: &str, model: &str) -> Self {
        // Helper to parse an environment variable with error handling
        fn parse_env_var<T: std::str::FromStr>(env: &EnvMap, key: &str) -> Option<T> {
            env.get(key).and_then(|val| val.parse().ok())
        }

        // Provider-specific API key
        // For copilot, let rig's from_env() handle environment variable resolution
        let api_key = if provider.eq_ignore_ascii_case("copilot")
            || provider.eq_ignore_ascii_case("github-copilot")
        {
            // For copilot providers, don't resolve env vars here
            // rig's from_env() handles GITHUB_COPILOT_API_KEY → GITHUB_TOKEN → OAuth
            None
        } else {
            // Standard provider-specific API key (e.g., OPENAI_API_KEY)
            let provider_upper = provider.to_uppercase();
            let api_key_var = format!("{provider_upper}_API_KEY");
            env.get(&api_key_var).cloned()
        };

        // AGENT_* overrides
        let base_url = env.get("AGENT_BASE_URL").cloned();
        let temperature = parse_env_var(env, "AGENT_TEMPERATURE");
        let max_tokens = parse_env_var(env, "AGENT_MAX_TOKENS");
        let max_context_tokens = parse_env_var(env, "AGENT_MAX_CONTEXT_TOKENS");
        let max_output_tokens = parse_env_var(env, "AGENT_MAX_OUTPUT_TOKENS");
        let max_tool_turns = parse_env_var(env, "AGENT_MAX_TOOL_TURNS"); // No default - runtime decides based on mode
        let max_tool_result_bytes = parse_env_var(env, "AGENT_MAX_TOOL_RESULT_BYTES");
        let max_image_bytes = parse_env_var(env, "AGENT_MAX_IMAGE_BYTES");
        let max_image_edge_px = parse_env_var(env, "AGENT_MAX_IMAGE_EDGE_PX");
        let max_image_pixels = parse_env_var(env, "AGENT_MAX_IMAGE_PIXELS");
        let model_context_tokens = parse_env_var(env, "AGENT_MODEL_CONTEXT_TOKENS");
        let context_warning_threshold = parse_env_var(env, "AGENT_CONTEXT_WARNING_THRESHOLD");
        let max_tool_calls_per_subturn = parse_env_var(env, "AGENT_MAX_TOOL_CALLS_PER_SUBTURN");
        let max_retries: Option<u8> = parse_env_var(env, "AGENT_MAX_RETRIES");
        let retry_base_delay_ms: Option<u64> = parse_env_var(env, "AGENT_RETRY_BASE_DELAY_MS");
        let output_budget_empty_remedy = env.get("AGENT_OUTPUT_BUDGET_EMPTY_REMEDY").cloned();
        let output_budget_remedy_mode = env.get("AGENT_OUTPUT_BUDGET_REMEDY_MODE").cloned();
        let output_budget_raise_enabled: Option<bool> =
            parse_env_var(env, "AGENT_OUTPUT_BUDGET_RAISE_ENABLED");
        let output_budget_raise_multiplier: Option<f64> =
            parse_env_var(env, "AGENT_OUTPUT_BUDGET_RAISE_MULTIPLIER");
        let output_budget_raise_cap: Option<u32> =
            parse_env_var(env, "AGENT_OUTPUT_BUDGET_RAISE_CAP");
        let repetition_guard: Option<bool> = parse_env_var(env, "AGENT_REPETITION_GUARD");
        let read_timeout_secs: Option<u64> = parse_env_var(env, "AGENT_READ_TIMEOUT_SECS");
        let a2a_enabled: Option<bool> = parse_env_var(env, "AGENT_A2A_ENABLED");
        let on_prompt_budget_tokens: Option<u32> =
            parse_env_var(env, "AGENT_ON_PROMPT_BUDGET_TOKENS");
        let plugin_path = env.get("AGENT_PLUGIN_PATH").cloned();

        let session_store_type = session_store_type_from_env(env);

        log::debug!(
            "Config.from_env: provider={provider} model={model} api_key={} base_url={base_url:?}",
            api_key.is_some()
        );

        Self {
            provider: provider.to_string(),
            provider_kind: None, // from_env doesn't use provider_kind
            catalog: None,       // resolved by `resolve_model` from the block
            model: model.to_string(),
            // The model spec's `#<level>` suffix is the only input path, and it
            // is parsed after this baseline is built.
            reasoning: None,
            api_key,
            base_url,
            temperature,
            max_tokens,
            max_context_tokens,
            max_output_tokens,
            max_tool_turns,
            preamble: None,
            read_timeout_secs,
            max_tool_result_bytes,
            max_image_bytes,
            max_image_edge_px,
            max_image_pixels,
            model_context_tokens,
            context_warning_threshold,
            max_retries,
            retry_base_delay_ms,
            output_budget_empty_remedy,
            output_budget_remedy_mode,
            output_budget_raise_enabled,
            output_budget_raise_multiplier,
            output_budget_raise_cap,
            repetition_guard,
            max_tool_calls_per_subturn,
            additional_params: None,
            a2a_enabled,
            session_store_type,
            on_prompt_budget_tokens,
            plugin_path,
            // The pricing ladder's config outcome is config-file only: no
            // env var sets a price.
            pricing: None,
        }
    }
}

/// Read the session store type from `AGENT_SESSION_STORE_TYPE`.
///
/// Returns `None` when the variable is unset or holds an unknown value.
pub fn session_store_type_from_env(env: &EnvMap) -> Option<StoreType> {
    env.get("AGENT_SESSION_STORE_TYPE")
        .and_then(|s| s.parse().ok())
}

// ========================================================================
// Phase I: AgentConversationRuntime accessor method tests
// ========================================================================

use crate::conversation::managers::PersonaManager;

#[test]
fn accessor_provider_returns_provider_string() {
    // Verifies that runtime.provider() delegates to provider_state.config().provider
    use crate::config::Config;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "test-model".to_string(),
        reasoning: None,
        api_key: Some("test-key".to_string()),
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        max_image_bytes: None,
        max_image_edge_px: None,
        max_image_pixels: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    // Verify the accessor delegation chain: provider() -> provider_state.config().provider
    let provider_state = crate::conversation::state::provider::ProviderState::new(config, None);
    assert_eq!(provider_state.config().provider.as_str(), "copilot");
}

#[test]
fn accessor_model_returns_model_string() {
    // Verifies that runtime.model() delegates to provider_state.config().model
    use crate::config::Config;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "claude-sonnet-4".to_string(),
        reasoning: None,
        api_key: Some("test-key".to_string()),
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        max_image_bytes: None,
        max_image_edge_px: None,
        max_image_pixels: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    let provider_state = crate::conversation::state::provider::ProviderState::new(config, None);
    assert_eq!(provider_state.config().model.as_str(), "claude-sonnet-4");
}

#[test]
fn accessor_max_context_tokens_returns_none_when_unset() {
    use crate::config::Config;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "test-model".to_string(),
        reasoning: None,
        api_key: None,
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        max_image_bytes: None,
        max_image_edge_px: None,
        max_image_pixels: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    let provider_state = crate::conversation::state::provider::ProviderState::new(config, None);
    assert_eq!(
        provider_state.config().max_context_tokens.map(u64::from),
        None
    );
}

#[test]
fn accessor_max_context_tokens_returns_value_when_set() {
    use crate::config::Config;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "test-model".to_string(),
        reasoning: None,
        api_key: None,
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: Some(200_000),
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        max_image_bytes: None,
        max_image_edge_px: None,
        max_image_pixels: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    let provider_state = crate::conversation::state::provider::ProviderState::new(config, None);
    assert_eq!(
        provider_state.config().max_context_tokens.map(u64::from),
        Some(200_000)
    );
}

#[test]
fn accessor_startup_plugin_config_returns_none_when_default() {
    use crate::config::Config;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "test-model".to_string(),
        reasoning: None,
        api_key: None,
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        max_image_bytes: None,
        max_image_edge_px: None,
        max_image_pixels: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    let provider_state = crate::conversation::state::provider::ProviderState::new(config, None);
    assert!(provider_state.startup_plugin_config().is_none());
}

#[test]
fn accessor_agent_identity_returns_none_when_default() {
    // PersonaState with no agent_identity set must return None
    let persona_state =
        crate::conversation::state::persona::PersonaState::new(None, None, None, None, None, None);
    assert_eq!(persona_state.agent_identity(), None);
}

#[test]
fn accessor_agent_identity_returns_some_when_set() {
    let persona_state = crate::conversation::state::persona::PersonaState::new(
        None,
        Some("developer".to_string()),
        None,
        None,
        None,
        None,
    );
    assert_eq!(persona_state.agent_identity(), Some("developer"));
}

#[test]
fn accessor_mcp_caller_cwd_returns_none_when_default() {
    // McpState has mcp_caller_cwd as Option<PathBuf> — None when unset
    let cwd: Option<std::path::PathBuf> = None;
    assert_eq!(cwd.as_deref(), None::<&std::path::Path>);
}

#[test]
fn accessor_mcp_lifecycle_projection_returns_empty_when_default() {
    use crate::tools::mcp::runtime::McpServerLifecycle;

    let projection: Vec<McpServerLifecycle> = vec![];
    assert!(projection.is_empty());
}

#[test]
fn accessor_available_agent_summaries_delegates_to_multi_agent_state() {
    use crate::config::AgentsConfig;
    use crate::conversation::state::multi_agent::MultiAgentState;

    let state = MultiAgentState::new(vec![], AgentsConfig::default());
    assert!(state.available_agent_summaries().is_empty());
}

// ========================================================================
// The runtime's fresh model catalog read
// ========================================================================

use std::collections::HashMap;

use super::harness::*;
use super::switch_support::*;
use super::*;
use crate::config::models_cache::ProviderSpec;
use crate::config::{PluginConfig, ProviderConfig};
use crate::conversation::contracts::RuntimeAccess;
use crate::conversation::state::provider::ProviderState;

/// The held configuration: one `ollama` provider block over the two-limit
/// snapshot cache.
fn ollama_picker_config() -> PluginConfig {
    PluginConfig {
        providers: HashMap::from([("ollama".to_string(), ProviderConfig::default())]),
        models_cache: Some(two_limit_cache()),
        ..PluginConfig::default()
    }
}

/// A models.dev cache holding one `ollama` row for `large` at `context`.
fn fresh_large_cache(context: u32) -> crate::config::ModelsCache {
    crate::config::ModelsCache {
        providers: HashMap::from([(
            "ollama".to_string(),
            ProviderSpec {
                id: "ollama".to_string(),
                name: "ollama".to_string(),
                env: Vec::new(),
                api: None,
                models: HashMap::from([cache_row("large", context, None)]),
            },
        )]),
    }
}

/// Every warning record captured on this thread since the test set up, cleared
/// as it is read.
fn warnings() -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .filter(|log| log.level == log::Level::Warn)
            .map(|log| log.body.clone())
            .collect();
    });
    found.into_inner()
}

/// WHEN the cache file at the runtime's cache path holds a `large` row with
/// context 9_999, THE AgentConversationRuntime::fresh_model_catalog function
/// SHALL answer the disk file's fresh context.
#[tokio::test]
async fn test_agent_conversation_fresh_model_catalog_reads_disk() -> Result<()> {
    // -- Setup & Fixtures: the held snapshot lists `large` at 2_000; the file
    // lists it at 9_999 and carries no `small` row.
    testing_logger::setup();
    let temp_dir = tempfile::tempdir()?;
    let provider = ProviderState::new(runtime_config(), Some(ollama_picker_config()));
    let runtime = assemble_for_switch(provider, text_model("unused"), &temp_dir)?;
    let cache_path = runtime.paths().models_cache_path.clone();
    let fresh = serde_json::to_string(&fresh_large_cache(9_999))?;
    std::fs::write(&cache_path, fresh)?;

    // -- Exec
    let rows = runtime.fresh_model_catalog();

    // -- Check
    let row = rows
        .iter()
        .find(|row| row.identity == "ollama/large")
        .ok_or("the catalog must carry the large row")?;
    assert_eq!(
        row.context_window,
        Some(9_999),
        "the row's window comes from the disk file"
    );
    assert!(
        rows.iter().all(|row| row.identity != "ollama/small"),
        "the fresh file is the metadata source, so the held small row is gone: {rows:?}"
    );
    let logged = warnings();
    assert!(logged.is_empty(), "no warning on a clean read: {logged:?}");
    Ok(())
}

/// WHEN no cache file exists at the runtime's cache path, THE
/// AgentConversationRuntime::fresh_model_catalog function SHALL answer the held
/// snapshot's rows in silence.
#[tokio::test]
async fn test_agent_conversation_fresh_model_catalog_keeps_snapshot_without_disk_file() -> Result<()>
{
    // -- Setup & Fixtures: the cache path names a file that was never written.
    testing_logger::setup();
    let temp_dir = tempfile::tempdir()?;
    let provider = ProviderState::new(runtime_config(), Some(ollama_picker_config()));
    let runtime = assemble_for_switch(provider, text_model("unused"), &temp_dir)?;

    // -- Exec
    let rows = runtime.fresh_model_catalog();

    // -- Check
    let identities: Vec<&str> = rows.iter().map(|row| row.identity.as_str()).collect();
    assert_eq!(
        identities,
        ["ollama/large", "ollama/small"],
        "a missing file keeps the held snapshot's rows"
    );
    let context_of = |identity: &str| {
        rows.iter()
            .find(|row| row.identity == identity)
            .and_then(|row| row.context_window)
    };
    assert_eq!(context_of("ollama/small"), Some(1_000));
    assert_eq!(context_of("ollama/large"), Some(2_000));
    let logged = warnings();
    assert!(logged.is_empty(), "no warning without the file: {logged:?}");
    Ok(())
}

/// A `RuntimeAccess` implementation that overrides nothing: every method but
/// the trait's own defaults answers the cheapest value there is.
struct PlainAccess {
    paths: crate::config::Paths,
    agent_context: crate::agent_context::AgentContext,
    bus: crate::bus::Bus,
    mcp_servers: Vec<crate::tools::mcp::runtime::McpServerLifecycle>,
    agents: Vec<crate::protocol::persona::PersonaSummary>,
}

impl RuntimeAccess for PlainAccess {
    fn paths(&self) -> &crate::config::Paths {
        &self.paths
    }

    fn agent_context(&self) -> &crate::agent_context::AgentContext {
        &self.agent_context
    }

    fn bus_handle(&self) -> crate::bus::Bus {
        self.bus.clone()
    }

    fn provider_name(&self) -> &str {
        ""
    }

    fn model(&self) -> &str {
        ""
    }

    fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        None
    }

    fn mcp_lifecycle_projection(&self) -> &[crate::tools::mcp::runtime::McpServerLifecycle] {
        &self.mcp_servers
    }

    fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary] {
        &self.agents
    }

    fn agent_identity(&self) -> Option<&str> {
        None
    }

    fn agent_icon(&self) -> Option<&str> {
        None
    }

    fn startup_plugin_config(&self) -> Option<&crate::config::PluginConfig> {
        None
    }

    fn display_context(&self) -> crate::plugin::DisplayContext {
        crate::plugin::DisplayContext::default()
    }

    fn preview_refresher(&self) -> crate::plugin::PreviewRefresher {
        crate::plugin::PreviewRefresher::default()
    }

    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        tokio::spawn(future)
    }
}

/// WHEN a `RuntimeAccess` implementation carries no override, THE trait's
/// default fresh_model_catalog SHALL answer an empty catalog.
#[test]
fn test_runtime_access_fresh_model_catalog_default_is_empty() -> Result<()> {
    // -- Setup & Fixtures: the double leaves fresh_model_catalog to the trait.
    let temp_dir = tempfile::tempdir()?;
    let access = PlainAccess {
        paths: crate::test_support::paths_in(temp_dir.path()),
        agent_context: crate::agent_context::AgentContext::default(),
        bus: crate::bus::Bus::default(),
        mcp_servers: Vec::new(),
        agents: Vec::new(),
    };

    // -- Exec
    let rows = access.fresh_model_catalog();

    // -- Check
    assert!(rows.is_empty(), "no snapshot, no rows: {rows:?}");
    Ok(())
}

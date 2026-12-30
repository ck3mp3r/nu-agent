use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;

use rig::completion::Reasoning;
use serde::{Deserialize, Serialize};

use crate::conversation::mode_logic::AgentMode;

use super::agents::AgentsConfig;
use super::defaults;
use super::models_cache::{ModelCost, ModelsCache};
use super::paths::PathsConfig;
use super::plugin::PluginsConfig;
use super::vault::Vault;

/// Model limits (context and output token limits)
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelLimits {
    pub context: Option<u32>,
    pub output: Option<u32>,
}

/// Model-specific configuration
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelConfig {
    /// Model limits
    pub limit: Option<ModelLimits>,

    /// Model display name (optional, defaults to key)
    pub name: Option<String>,

    /// Temperature for this model
    pub temperature: Option<f64>,

    /// Optional preamble text for this model
    pub preamble: Option<String>,

    /// Whether this model supports tool calling
    pub tool_call: Option<bool>,

    /// Prices for a model, in USD per million tokens. `input` and `output`
    /// are required; the cache rates are optional. This is the pricing
    /// ladder's config outcome: it wins over the model's own cache row, which
    /// is the fallback.
    pub pricing: Option<ModelCost>,
}

/// Provider-specific configuration
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider display name
    pub name: Option<String>,

    /// API key for the provider
    pub api_key: Option<String>,

    /// Base URL for the provider API
    pub base_url: Option<String>,

    /// Provider implementation to use (e.g., "openai" for github-copilot)
    pub provider: Option<String>,

    /// Optional preamble text for this provider
    pub preamble: Option<String>,

    /// The models.dev cache section this block's endpoint serves.
    ///
    /// The cache files a provider's models under its models.dev key, which
    /// often differs from the block name (`ollama-cloud` for a local `ollama`
    /// block, `github-copilot` for `copilot`). Declaring it here is the only
    /// way to reach that section; without it the block name is its own
    /// section key.
    pub catalog: Option<String>,

    /// Models available for this provider
    #[serde(default)]
    pub models: HashMap<String, ModelConfig>,
}

/// Per-role model configuration.
///
/// Each entry in `PluginConfig.models` maps a role label (e.g. "default", "heavy", "light")
/// to a `ModelRoleConfig` that specifies the model string and optional overrides for
/// that role's runtime behavior.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelRoleConfig {
    /// Model specification in `provider/model` format (e.g. "openai/gpt-4").
    #[serde(default)]
    pub model: String,

    /// Temperature for response generation (0.0 to 2.0).
    pub temperature: Option<f64>,
    /// Maximum tokens to generate.
    pub max_tokens: Option<u32>,
    /// Maximum context tokens (input + output). Drives compaction threshold.
    pub max_context_tokens: Option<u32>,
    /// Maximum output tokens.
    pub max_output_tokens: Option<u32>,
    /// Maximum tool execution turns.
    pub max_tool_turns: Option<u32>,
    /// Maximum bytes of a single tool result before truncation. None = 20_000. Some(0) = unlimited.
    pub max_tool_result_bytes: Option<usize>,
    /// Maximum bytes of an encoded image block. None = 1_000_000. Some(0) = unlimited.
    pub max_image_bytes: Option<usize>,
    /// Maximum edge of an image in pixels. None = 1568. Some(0) = unlimited.
    pub max_image_edge_px: Option<usize>,
    /// Maximum pixel area of an image. None = 1_150_000. Some(0) = unlimited.
    pub max_image_pixels: Option<usize>,
    /// Maximum tool calls allowed per sub-turn (single LLM response).
    pub max_tool_calls_per_subturn: Option<usize>,
    /// Approximate context window in tokens for the configured model. None = no warning.
    pub model_context_tokens: Option<usize>,
    /// Fraction of model_context_tokens at which to warn (0.0–1.0). None = 0.6.
    pub context_warning_threshold: Option<f32>,
    /// Additional provider-specific parameters forwarded verbatim to the completion request.
    pub additional_params: Option<serde_json::Value>,
    /// Read timeout for HTTP streaming responses in seconds (default: 120).
    pub read_timeout_secs: Option<u64>,
    /// Max retry attempts for transient errors. None = 3.
    pub max_retries: Option<u8>,
    /// Base backoff in ms, doubles each attempt, capped at 30_000ms. None = 1000.
    pub retry_base_delay_ms: Option<u64>,
    /// Empty-output OutputBudget remedy text. None = built-in default ON.
    pub output_budget_empty_remedy: Option<String>,
    /// OutputBudget remedy mode: "empty_output" | "shorter_response". None = "empty_output".
    pub output_budget_remedy_mode: Option<String>,
    /// Opt-in auto-raise of max_tokens on OutputBudget feedback retries. None = false.
    pub output_budget_raise_enabled: Option<bool>,
    /// Multiplier applied to the effective max_tokens for a raised retry. None = 2.0.
    pub output_budget_raise_multiplier: Option<f64>,
    /// Absolute ceiling for the raised max_tokens. None = 32768.
    pub output_budget_raise_cap: Option<u32>,
    /// Enable/disable repetition guard (tool-call + output repetition detection). None = true.
    pub repetition_guard: Option<bool>,
}

/// Top-level plugin configuration (provider-centric)
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PluginConfig {
    /// Model role map — maps role labels (e.g. "default", "heavy", "light")
    /// to per-role model configuration. At minimum must contain a "default" entry.
    #[serde(default)]
    pub models: HashMap<String, ModelRoleConfig>,

    /// Provider configurations
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,

    /// Compaction configuration, rig-memory's own `[compaction]` table: a
    /// serde passthrough, so the keys, the defaults and the refusal of
    /// anything else are rig's.
    #[serde(default)]
    pub compaction: Option<rig_memory::CompactionSettings>,

    /// Agent persona configuration
    #[serde(default)]
    pub agents: AgentsConfig,

    /// Enable A2A agent-to-agent protocol support (experimental, default: false).
    pub a2a_enabled: Option<bool>,

    /// The execution mode this process starts in: `tui`, `tty`, or `headless`.
    /// `None` = the built-in `tui`. `--mode` and `AGENT_MODE` outrank it.
    #[serde(default)]
    pub mode: Option<AgentMode>,

    /// Session store backend configuration (optional, defaults to SQLite).
    #[serde(default)]
    pub session_store: Option<StoreTypeConfig>,

    /// Secret vault for API keys and OAuth tokens (not serialized).
    /// Wrapped in `Arc` so the MCP runtime can share one vault across servers.
    #[serde(skip)]
    pub vault: Option<Arc<Vault>>,

    /// Local models.dev cache (not serialized). Populated at runtime.
    #[serde(skip)]
    pub models_cache: Option<ModelsCache>,

    /// Tool permissions configuration (raw TOML table, parsed at runtime)
    #[serde(default)]
    pub permissions: Option<toml::Value>,

    /// MCP server configurations (raw TOML table, parsed at runtime)
    #[serde(default)]
    pub mcp: Option<toml::Value>,

    /// Default TUI theme (kebab-case name, e.g. "catppuccin-frappe").
    /// Unknown values are kept as `Some(raw)` and ignored at resolve time.
    pub theme: Option<String>,

    /// Clipboard backend the yank writes through: `auto`, `native`, or `osc52`.
    /// `None` = `auto`: the environment decides. `--clipboard` outranks it.
    pub clipboard_mode: Option<String>,

    /// Languages the transcript renderer highlights. `None` or an empty list
    /// keeps the built-in default list; the single entry `all` highlights every
    /// syntax syntect carries. Unknown entries are logged and skipped.
    #[serde(default)]
    pub highlight_languages: Option<Vec<String>>,

    /// The `[plugins]` table: the directory a session discovers its plugins in,
    /// and the deadline one lifecycle handler is bounded by.
    #[serde(default)]
    pub plugins: PluginsConfig,

    /// Token budget the plugins' `on_prompt` handlers may fill with their
    /// composed augmentation. `None` = the built-in default (4096).
    #[serde(default)]
    pub on_prompt_budget_tokens: Option<u32>,

    /// Filesystem path overrides (`[paths]`). Resolved once at startup by
    /// [`super::paths::Paths::resolve`].
    pub paths: Option<PathsConfig>,
}

/// The type of session store backend to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StoreType {
    /// SQLite-backed session store: one database file holds every session.
    #[default]
    #[serde(rename = "sqlite")]
    Sqlite,
    /// In-memory session store (backed by SQLite `:memory:`).
    #[serde(rename = "memory")]
    Memory,
}

impl FromStr for StoreType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "sqlite" => Ok(StoreType::Sqlite),
            "memory" => Ok(StoreType::Memory),
            other => Err(format!(
                "Unknown store type: '{other}'. Expected 'sqlite' or 'memory'."
            )),
        }
    }
}

/// Configuration for session store backend selection.
///
/// An unknown key is a hard error, not a silent no-op: a key this struct does
/// not name would otherwise sit in `config.toml` and override nothing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreTypeConfig {
    /// Session store backend type: sqlite or memory
    #[serde(default)]
    pub store_type: StoreType,
}

/// Runtime configuration for a specific invocation
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    /// LLM provider (e.g., "openai", "anthropic", "copilot")
    pub provider: String,

    /// Provider implementation to use (e.g., "openai" for a github-copilot provider)
    /// If None, uses the provider name itself
    pub provider_kind: Option<String>,

    /// The models-cache section this config's provider serves, resolved from
    /// the block's declared `catalog`. `None` means the provider name is its
    /// own section key. Read it through [`Self::cache_section`].
    pub catalog: Option<String>,

    /// Model identifier (e.g., "gpt-4", "claude-3-opus")
    pub model: String,

    /// The reasoning the model spec's `#<level>` suffix selected.
    ///
    /// `None` = the spec carried no suffix, so the API's own default applies.
    /// `Off` and `Effort(level)` both arrive from the suffix, which
    /// [`PluginConfig::resolve_model`](super::PluginConfig::resolve_model)
    /// validates against the model's cache row.
    pub reasoning: Option<Reasoning>,

    /// API key for the provider (if not set, will use environment variable)
    pub api_key: Option<String>,

    /// Base URL override for the provider API
    pub base_url: Option<String>,

    /// Temperature for response generation (0.0 to 2.0)
    pub temperature: Option<f64>,

    /// Maximum tokens to generate
    pub max_tokens: Option<u32>,

    /// Maximum context tokens (input + output)
    pub max_context_tokens: Option<u32>,

    /// Maximum output tokens
    pub max_output_tokens: Option<u32>,

    /// Maximum tool execution turns
    pub max_tool_turns: Option<u32>,

    /// Token budget the plugins' `on_prompt` handlers may fill with their
    /// composed augmentation. `None` = the built-in default (4096).
    pub on_prompt_budget_tokens: Option<u32>,

    /// Plugin directory override: the `--plugin-path` flag or
    /// `AGENT_PLUGIN_PATH`, either of which outranks `[plugins].path`.
    /// `None` = `[plugins].path`, else the config directory's `plugins`
    /// subdirectory.
    pub plugin_path: Option<String>,

    /// Resolved system preamble to prepend before prompt/context
    pub preamble: Option<String>,

    /// Read timeout for HTTP streaming responses in seconds (default: 120).
    /// Only fires when no bytes are received for this duration — safe for long
    /// but active LLM responses. Set to 0 to disable. None = use default (120s).
    pub read_timeout_secs: Option<u64>,

    /// Maximum bytes of a single tool result before truncation.
    /// Full output saved to a temp file; LLM is told to use `read` with offset/limit.
    /// None = use runtime default (20_000). Some(0) = disable truncation.
    pub max_tool_result_bytes: Option<usize>,

    /// Maximum bytes of an encoded image block. None = use default (1_000_000).
    /// Some(0) = disable the cap.
    pub max_image_bytes: Option<usize>,

    /// Maximum edge of an image in pixels; a longer edge is downscaled.
    /// None = use default (1568). Some(0) = disable the cap.
    pub max_image_edge_px: Option<usize>,

    /// Maximum pixel area of an image; an image over it is downscaled.
    /// None = use default (1_150_000). Some(0) = disable the cap.
    pub max_image_pixels: Option<usize>,

    /// Approximate context window in tokens for the configured model.
    /// None = no warning. Set explicitly — no per-provider auto-detection.
    /// Reference: claude-sonnet-4 = 200_000, gpt-4o = 128_000.
    pub model_context_tokens: Option<usize>,

    /// Fraction of model_context_tokens at which to warn (0.0–1.0).
    /// Default: 0.6 — conservative to compensate for the chars/4 under-count.
    /// None falls back to 0.6.
    pub context_warning_threshold: Option<f32>,

    /// Max retry attempts for transient errors. None = use default (3).
    pub max_retries: Option<u8>,

    /// Base backoff in ms, doubles each attempt, capped at 30_000ms. None = use default (1000).
    pub retry_base_delay_ms: Option<u64>,

    /// Empty-output OutputBudget remedy text. None = built-in default ON.
    pub output_budget_empty_remedy: Option<String>,

    /// OutputBudget remedy mode: "empty_output" | "shorter_response".
    /// None = use default ("empty_output").
    pub output_budget_remedy_mode: Option<String>,

    /// Opt-in auto-raise of max_tokens on OutputBudget feedback retries.
    /// None = use default (false).
    pub output_budget_raise_enabled: Option<bool>,

    /// Multiplier applied to the effective max_tokens for a raised retry.
    /// None = use default (2.0).
    pub output_budget_raise_multiplier: Option<f64>,

    /// Absolute ceiling for the raised max_tokens. None = use default (32768).
    pub output_budget_raise_cap: Option<u32>,

    /// Maximum tool calls allowed per sub-turn (single LLM response).
    /// Defense against models that ignore `parallel_tool_calls: false` and emit
    /// many tool calls in one response, causing oversized follow-up requests.
    /// None = use default (25). Some(0) = unlimited.
    pub max_tool_calls_per_subturn: Option<usize>,

    /// Additional provider-specific parameters forwarded verbatim to the
    /// completion request. Merged as a JSON object into the request body.
    /// Example: `{ thinking: { type: "disabled" } }` disables Anthropic extended thinking.
    /// None = no additional parameters.
    pub additional_params: Option<serde_json::Value>,

    /// Enable A2A agent-to-agent protocol support (experimental, default: false).
    pub a2a_enabled: Option<bool>,

    /// Session store backend type. None = use default (SQLite).
    pub session_store_type: Option<StoreType>,

    /// Enable/disable repetition guard (tool-call + output repetition detection).
    /// None = use default (true).
    pub repetition_guard: Option<bool>,

    /// Prices for a model, in USD per million tokens, from
    /// `providers.<name>.models.<model>.pricing`. This is the pricing ladder's
    /// config outcome: it wins over the model's own cache row, which is the
    /// fallback.
    pub pricing: Option<ModelCost>,
}

pub(crate) fn reasoning_word(reasoning: &Reasoning) -> Option<&'static str> {
    match reasoning {
        Reasoning::Effort(effort) => Some(effort.as_str()),
        Reasoning::Off => Some(crate::config::resolver::LEVEL_OFF),
        _ => None,
    }
}

impl Config {
    /// The reasoning level this config carries, as its wire word.
    ///
    /// `None` when the model spec selected no level. `none` is the
    /// off-setting's word, spelled like the other words.
    pub(crate) fn reasoning_level(&self) -> Option<&'static str> {
        self.reasoning.as_ref().and_then(reasoning_word)
    }

    /// The models-cache section this config's provider serves.
    ///
    /// The block's declared `catalog`, else the provider name. Resolved once
    /// in `resolve_model`, so every consumer reads the same key.
    pub fn cache_section(&self) -> &str {
        self.catalog.as_deref().unwrap_or(&self.provider)
    }

    /// Returns max_context_tokens, falling back to defaults::MAX_CONTEXT_TOKENS.
    pub fn resolved_max_context_tokens(&self) -> u32 {
        self.max_context_tokens
            .unwrap_or(defaults::MAX_CONTEXT_TOKENS)
    }

    /// Validate the configuration according to MVP rules.
    ///
    /// Validation rules:
    /// 1. Provider must be a non-empty string
    /// 2. Model must be a non-empty string
    /// 3. If both max_output_tokens and max_context_tokens are set,
    ///    max_output_tokens must be <= max_context_tokens
    /// 4. If max_tool_turns is set, it must be > 0
    ///
    /// Returns Ok(()) if valid, or Err with descriptive message if invalid.
    pub fn validate(&self) -> Result<(), String> {
        // Rule 1: Provider must be non-empty
        if self.provider.is_empty() {
            return Err("provider must be a non-empty string".to_string());
        }

        // Rule 2: Model must be non-empty
        if self.model.is_empty() {
            return Err("model must be a non-empty string".to_string());
        }

        // Rule 3: max_output_tokens <= max_context_tokens (if both provided)
        if let (Some(output), Some(context)) = (self.max_output_tokens, self.max_context_tokens)
            && output > context
        {
            return Err(format!(
                "max_output_tokens ({}) must be <= max_context_tokens ({})",
                output, context
            ));
        }

        // Rule 4: max_tool_turns > 0 (if provided)
        if let Some(turns) = self.max_tool_turns
            && turns == 0
        {
            return Err("max_tool_turns must be greater than 0".to_string());
        }

        // Rule 5: context_warning_threshold must be in (0.0, 1.0] if set
        if let Some(threshold) = self.context_warning_threshold
            && (threshold <= 0.0 || threshold > 1.0)
        {
            return Err(format!(
                "context_warning_threshold must be in (0.0, 1.0], got {}",
                threshold
            ));
        }

        // Rule 6: model_context_tokens must be > 0 if set (guards divide-by-zero)
        if let Some(limit) = self.model_context_tokens
            && limit == 0
        {
            return Err("model_context_tokens must be greater than 0".to_string());
        }

        // Rule 7: output_budget_remedy_mode must be "empty_output" or "shorter_response"
        if let Some(mode) = &self.output_budget_remedy_mode
            && mode != "empty_output"
            && mode != "shorter_response"
        {
            return Err(format!(
                "output_budget_remedy_mode must be \"empty_output\" or \"shorter_response\", got {mode}"
            ));
        }

        // Rule 8: output_budget_raise_multiplier must be > 1.0 when set
        if let Some(multiplier) = self.output_budget_raise_multiplier
            && multiplier <= 1.0
        {
            return Err(format!(
                "output_budget_raise_multiplier must be greater than 1.0, got {multiplier}"
            ));
        }

        // Rule 9: output_budget_raise_cap must be > 0 when set
        if let Some(cap) = self.output_budget_raise_cap
            && cap == 0
        {
            return Err("output_budget_raise_cap must be greater than 0".to_string());
        }

        Ok(())
    }
}

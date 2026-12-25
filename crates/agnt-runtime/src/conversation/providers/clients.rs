//! The per-vendor client builders: environment, base URL, and auth headers.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rig::http_client::{HttpClientExt, ReqwestClient};
use rig::providers::auth::{AuthError, DeviceCodeHandler, FileTokenStore};
use rig::providers::copilot;
use rig::providers::copilot::auth::{AuthSource, Authenticator};

use crate::config::copilot_tokens::copilot_token_dir;
use crate::config::{Config, defaults};
use crate::error::RuntimeError;
use crate::utils::crypto::ensure_crypto_provider;
use crate::utils::env_map::EnvMap;

/// Build a shared HTTP client with a connect timeout and optional read timeout.
///
/// Read timeout: defaults to 120s — fires only when no bytes received for the duration.
///   Pass `Some(0)` to disable. This is safe for long active LLM responses.
/// Uses system certificate store via rustls-native-certs (supports corporate CAs).
pub(crate) fn build_http_client(
    read_timeout_secs: Option<u64>,
) -> Result<reqwest::Client, RuntimeError> {
    ensure_crypto_provider();
    let read_timeout = read_timeout_secs.unwrap_or(defaults::READ_TIMEOUT_SECS);
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .pool_idle_timeout(Some(Duration::from_secs(55))) // evict before server-side idle timeout (~60-90s)
        .pool_max_idle_per_host(5);
    if read_timeout > 0 {
        builder = builder.read_timeout(Duration::from_secs(read_timeout));
    }
    builder
        .build()
        .map_err(|e| RuntimeError::Custom(format!("Failed to build HTTP client: {e}")))
}

/// Resolve the credential directory: an explicit directory wins, otherwise
/// the platform default named by `env`. `None` means no directory can hold
/// credentials.
fn resolve_token_dir(token_dir: Option<&Path>, env: &EnvMap) -> Option<PathBuf> {
    token_dir
        .map(Path::to_path_buf)
        .or_else(|| copilot_token_dir(env))
}

/// Build a GitHub Copilot client, resolving credentials in priority order:
///
/// 1. Explicit `api_key` from plugin config or `--api-key` flag
/// 2. `GITHUB_COPILOT_API_KEY` / `COPILOT_API_KEY` environment variable
/// 3. `COPILOT_GITHUB_ACCESS_TOKEN` / `GITHUB_TOKEN` environment variable
/// 4. OAuth — cached credentials, refreshed through rig's `Authenticator`
///
/// Cases 1 and 2 are already exchanged Copilot session keys, so they are sent
/// as-is. Cases 3 and 4 resolve through rig's `Authenticator`: a GitHub access
/// token is exchanged for a session key, and a cached session key is reused.
/// The device flow stays disabled at runtime, so a cold cache reports that
/// sign-in is required instead of blocking a turn for up to 15 minutes.
///
/// Copilot is an OpenAI-shaped provider in rig 0.47: the client is an `OpenAI`
/// built on the Copilot dialect.
///
/// `env` supplies the environment variables, `token_dir` the credential
/// directory (an explicit one wins, else the platform default
/// ([`Paths::copilot_token_dir`](crate::config::Paths::copilot_token_dir))), and
/// `http` the transport.
pub(in crate::conversation) async fn build_copilot_client(
    config: &Config,
    env: &EnvMap,
    token_dir: Option<&Path>,
    http: impl HttpClientExt + 'static,
) -> Result<rig::providers::openai::OpenAI, RuntimeError> {
    let token_dir = resolve_token_dir(token_dir, env);
    // Base URL: config takes precedence, then env vars (same as rig's from_env)
    let base_url = config
        .base_url
        .clone()
        .or_else(|| non_empty(env, "GITHUB_COPILOT_API_BASE"))
        .or_else(|| non_empty(env, "COPILOT_BASE_URL"));

    // 1. Explicit api_key from --api-key flag or plugin config
    // 2. GITHUB_COPILOT_API_KEY / COPILOT_API_KEY env var
    let static_key = config
        .api_key
        .clone()
        .or_else(|| non_empty(env, "GITHUB_COPILOT_API_KEY"))
        .or_else(|| non_empty(env, "COPILOT_API_KEY"));

    // 3. COPILOT_GITHUB_ACCESS_TOKEN / GITHUB_TOKEN env var
    // 4. OAuth — cached credentials, refreshed through rig's `Authenticator`
    let source = if static_key.is_some() {
        None
    } else {
        Some(
            non_empty(env, "COPILOT_GITHUB_ACCESS_TOKEN")
                .or_else(|| non_empty(env, "GITHUB_TOKEN"))
                .map_or(AuthSource::OAuth, AuthSource::GitHubAccessToken),
        )
    };

    let Some(source) = source else {
        log::debug!("Copilot auth: using a configured Copilot API key");
        return Ok(copilot_client(
            static_key.unwrap_or_default(),
            base_url,
            http,
        ));
    };

    let token_dir = token_dir.ok_or_else(|| {
        RuntimeError::Custom(
            "GitHub Copilot credential directory unavailable: set XDG_CONFIG_HOME or HOME, \
             or pass an explicit token directory."
                .to_string(),
        )
    })?;

    log::debug!("Copilot auth: resolving {source:?} through the Authenticator");
    let authenticator = Authenticator::new(
        source,
        FileTokenStore::new(&token_dir),
        DeviceCodeHandler::default(),
        false,
    );

    let context = authenticator
        .auth_context(&http)
        .await
        .map_err(copilot_auth_error)?;

    Ok(copilot_client(
        context.api_key.expose().to_string(),
        base_url.or(context.api_base),
        http,
    ))
}

/// Connect an `OpenAI` client on the Copilot dialect.
fn copilot_client<H>(
    api_key: String,
    base_url: Option<String>,
    http: H,
) -> rig::providers::openai::OpenAI
where
    H: HttpClientExt + 'static,
{
    let mut config = rig::providers::openai::OpenAIConfig::with_key(&copilot::DIALECT, api_key);
    if let Some(url) = base_url {
        config = config.with_base_url(url);
    }
    config.connect(http)
}

/// Run the GitHub Copilot OAuth device-code flow.
///
/// Persists the credential record under `token_dir`
/// ([`Paths::copilot_token_dir`](crate::config::Paths::copilot_token_dir)) and
/// returns it. The device flow is allowed here — this is the interactive
/// sign-in path, unlike the runtime client builder.
pub async fn copilot_device_login(
    handler: DeviceCodeHandler,
    token_dir: PathBuf,
) -> Result<PathBuf, RuntimeError> {
    let http_client = build_http_client(None)?;
    let authenticator = Authenticator::new(
        AuthSource::OAuth,
        FileTokenStore::new(&token_dir),
        handler,
        true,
    );

    authenticator
        .auth_context(&ReqwestClient::from(http_client))
        .await
        .map_err(copilot_auth_error)?;

    Ok(token_dir)
}

/// Map a rig auth failure to an error, naming the sign-in command when
/// the failure is a missing credential. [`crate::conversation::copilot_auth`]
/// classifies it.
pub(super) fn copilot_auth_error(error: AuthError) -> RuntimeError {
    let message = error.to_string();
    if crate::conversation::copilot_auth::is_sign_in_required(&error) {
        return RuntimeError::Custom(format!(
            "{message} Run `agent provider auth login github-copilot` to sign in."
        ));
    }
    RuntimeError::Custom(format!("GitHub Copilot authentication failed: {message}"))
}

/// Look up `key`, treating an empty value as absent.
fn non_empty(env: &EnvMap, key: &str) -> Option<String> {
    env.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Build an OpenAI client using rig 0.47's config-and-connect pattern.
///
/// If config has an explicit `api_key`, uses the config with optional `base_url`.
/// Otherwise, reads `OPENAI_API_KEY` from the environment (also checks `OPENAI_BASE_URL`).
///
/// In rig 0.47 the completion route lives in the client's `OpenAIConfig`, set
/// here at build time: a `base_url` selects the Chat Completions route
/// (`/chat/completions`), which every OpenAI-compatible gateway serves; without
/// one the Responses route is used.
pub(in crate::conversation) fn build_openai_client(
    config: &Config,
) -> Result<rig::providers::openai::OpenAI, RuntimeError> {
    use rig::providers::openai::{OpenAIConfig, Route};

    log::debug!(
        "OpenAI client: api_key={} base_url={:?}",
        config.api_key.is_some(),
        config.base_url
    );

    let http_client = build_http_client(config.read_timeout_secs)?;

    let (key, base_url) = if let Some(key) = &config.api_key {
        (key.clone(), config.base_url.clone())
    } else {
        let key = std::env::var("OPENAI_API_KEY").map_err(|_| {
            RuntimeError::Custom(
                "OpenAI client initialization failed: OPENAI_API_KEY not set.".to_string(),
            )
        })?;
        (key, std::env::var("OPENAI_BASE_URL").ok())
    };

    let mut openai_config = OpenAIConfig::new(key);
    if let Some(url) = base_url {
        openai_config = openai_config.with_base_url(url).with_route(Route::Chat);
    }
    Ok(openai_config.connect(ReqwestClient::from(http_client)))
}

/// Build an Anthropic client using rig 0.47's config-and-connect pattern.
///
/// If config has an explicit `api_key`, uses the config with optional `base_url`.
/// Otherwise, reads `ANTHROPIC_API_KEY` from the environment.
pub(in crate::conversation) fn build_anthropic_client(
    config: &Config,
) -> Result<rig::providers::anthropic::Anthropic, RuntimeError> {
    use rig::providers::anthropic::AnthropicConfig;

    log::debug!("Anthropic client: api_key={}", config.api_key.is_some());

    let http_client = build_http_client(config.read_timeout_secs)?;

    let (key, base_url) = if let Some(key) = &config.api_key {
        (key.clone(), config.base_url.clone())
    } else {
        let key = std::env::var("ANTHROPIC_API_KEY").map_err(|_| {
            RuntimeError::Custom(
                "Anthropic client initialization failed: ANTHROPIC_API_KEY not set.".to_string(),
            )
        })?;
        (key, None)
    };

    let mut anthropic_config = AnthropicConfig::new(key);
    if let Some(url) = base_url {
        anthropic_config = anthropic_config.with_base_url(url);
    }
    Ok(anthropic_config.connect(ReqwestClient::from(http_client)))
}

/// Build an Ollama client.
///
/// `config.api_key` is optional: when set, it is passed to the client and sent
/// as a Bearer auth header for secured deployments (e.g. ollama-cloud); when
/// absent, no auth header is sent. If `config.base_url` is set, uses that URL.
/// Otherwise reads `OLLAMA_API_BASE_URL` from the environment (defaults to
/// `http://localhost:11434`).
pub(in crate::conversation) fn build_ollama_client(
    config: &Config,
) -> Result<rig::providers::ollama::Ollama, RuntimeError> {
    use rig::providers::ollama::OllamaConfig;

    let base_url = config.base_url.clone().unwrap_or_else(|| {
        std::env::var("OLLAMA_API_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:11434".to_string())
    });

    log::debug!("Ollama client: base_url={base_url}");

    let http_client = build_http_client(config.read_timeout_secs)?;

    let mut ollama_config = OllamaConfig::new().with_base_url(base_url);
    if let Some(key) = &config.api_key {
        ollama_config = ollama_config.with_api_key(key.clone());
    }
    Ok(ollama_config.connect(ReqwestClient::from(http_client)))
}

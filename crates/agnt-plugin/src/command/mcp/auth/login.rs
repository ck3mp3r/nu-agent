use std::sync::Arc;

use agnt_runtime::config::vault::{Vault, VaultProbes};
use agnt_runtime::tools::mcp::config::{McpConfig, McpServerConfig};
use agnt_runtime::tools::mcp::oauth_callback::{CallbackServer, DEFAULT_TIMEOUT_SECS};
use agnt_runtime::utils::process_env;
use nu_plugin::{EngineInterface, EvaluatedCall, PluginCommand, SimplePluginCommand};
use nu_protocol::{
    Category, Example, Handler, HandlerGuard, LabeledError, SignalAction, Signature, SyntaxShape,
    Value,
};

use crate::command::logging::{environment_level, install_logging};
use crate::plugin::AgentPlugin;
use crate::view::{McpAuthView, OAuthFields};

/// Validate that a server config is suitable for login (OAuth with a URL).
///
/// Returns `(server_url, oauth)` on success, or an error message on failure. The
/// returned fields are the auth config's own data, read out of the variant once,
/// so no caller matches the auth enum: the kind word in the refusal comes from
/// the same impl.
pub(crate) fn validate_login_config(
    server: &McpServerConfig,
) -> Result<(&str, OAuthFields<'_>), String> {
    let oauth = server.auth.oauth_fields().ok_or_else(|| {
        format!(
            "MCP server '{}' does not use OAuth authentication (auth type: {})",
            server.name,
            server.auth.label()
        )
    })?;

    let server_url = server.url.as_deref().ok_or_else(|| {
        format!(
            "MCP server '{}' has no URL configured (OAuth requires a server URL)",
            server.name
        )
    })?;

    Ok((server_url, oauth))
}

pub struct AgentAuthMcpLogin;

impl Default for AgentAuthMcpLogin {
    fn default() -> Self {
        Self
    }
}

impl SimplePluginCommand for AgentAuthMcpLogin {
    type Plugin = AgentPlugin;

    fn name(&self) -> &str {
        "agent mcp auth login"
    }

    fn description(&self) -> &str {
        "Authenticate with an MCP server via OAuth"
    }

    fn extra_description(&self) -> &str {
        "Runs the OAuth authorization-code flow with PKCE for a configured MCP server. \
         Opens a browser to the authorization URL and waits for the callback. \
         The MCP server must be configured with auth type 'oauth' in the plugin config."
    }

    fn search_terms(&self) -> Vec<&str> {
        vec!["auth", "login", "mcp", "oauth", "token"]
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![Example {
            description: "Authenticate with an MCP server via OAuth",
            example: "agent mcp auth login my-server",
            result: None,
        }]
    }

    fn signature(&self) -> Signature {
        Signature::build(PluginCommand::name(self))
            .required(
                "server",
                SyntaxShape::String,
                "MCP server name to authenticate with",
            )
            .category(Category::Experimental)
    }

    fn run(
        &self,
        plugin: &AgentPlugin,
        engine: &EngineInterface,
        call: &EvaluatedCall,
        _input: &Value,
    ) -> Result<Value, LabeledError> {
        install_logging(None, environment_level(), call.head)?;
        let result = (|| -> Result<Value, LabeledError> {
            let server_name: String = call.req(0)?;

            crate::block_on!(plugin, async {
                run_inner(engine, call, &server_name).await
            })
        })();
        agnt_runtime::logging::LogStore::flush_process_ring();
        result
    }
}

/// The login's cancellation hand.
///
/// nu delivers an interrupt to the handler the engine holds, so the handler is
/// nu's own boxed closure ([`Handler`]) and this type owns the watch end the
/// callback wait selects on. The registration is held here too: dropping it is
/// what unregisters the handler, so a finished or failed flow leaves none behind.
struct Cancellation {
    interrupted: tokio::sync::watch::Receiver<bool>,
    _registration: HandlerGuard,
}

impl Cancellation {
    /// Register the interrupt handler with `engine`, and keep it for the flow.
    fn register(engine: &EngineInterface) -> Result<Self, LabeledError> {
        let (interrupted_tx, interrupted) = tokio::sync::watch::channel(false);
        let handler: Handler = Box::new(move |action| {
            if matches!(action, SignalAction::Interrupt) {
                let _ = interrupted_tx.send(true);
            }
        });
        let registration = engine
            .register_signal_handler(handler)
            .map_err(|e| LabeledError::new(format!("Failed to register signal handler: {e}")))?;
        Ok(Self {
            interrupted,
            _registration: registration,
        })
    }

    /// Wait until the user interrupts the flow.
    async fn interrupted(&mut self) {
        let _ = self.interrupted.changed().await;
    }
}

async fn run_inner(
    engine: &EngineInterface,
    call: &EvaluatedCall,
    server_name: &str,
) -> Result<Value, LabeledError> {
    // 1. Load MCP config from plugin config
    let plugin_config = agnt_runtime::config::PluginConfig::load_bootstrap()
        .map_err(|e| LabeledError::new(format!("Failed to load config.toml: {e}")))?;
    let mcp_config = McpConfig::from_toml_config(&plugin_config)
        .map_err(|msg| LabeledError::new("Failed to load MCP config").with_label(msg, call.head))?;

    // 2. Find the server by name
    let server = mcp_config
        .mcp
        .iter()
        .find(|s| s.name == server_name)
        .ok_or_else(|| {
            LabeledError::new(format!("MCP server '{server_name}' not found in config")).with_label(
                format!("Available servers: {}", list_server_names(&mcp_config)),
                call.head,
            )
        })?;

    // 3. Validate the server config for login (OAuth + URL)
    let (server_url, oauth) = validate_login_config(server).map_err(LabeledError::new)?;

    let OAuthFields {
        client_id,
        client_secret,
        scope,
        redirect_uri,
    } = oauth;

    // Validate the server URL for SSRF protection
    agnt_runtime::tools::mcp::safe_http_client::validate_url(server_url).map_err(|e| {
        LabeledError::new(format!("Invalid MCP server URL for '{server_name}': {e}"))
    })?;

    // 5. Construct the vault
    let application_paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
        .map_err(|e| LabeledError::new(format!("Failed to resolve application paths: {e}")))?;
    let vault = Arc::new(
        Vault::auto_select(
            &process_env(),
            &application_paths.secrets_path,
            VaultProbes::default(),
        )
        .map_err(|e| LabeledError::new(e.to_string()))?,
    );

    // 6. Start callback server on a random port
    let callback_server = CallbackServer::start(0)
        .await
        .map_err(|e| LabeledError::new(format!("Failed to start callback server: {e}")))?;
    let actual_port = callback_server.port();

    // 7. Create AuthorizationManager with vault-backed stores
    let vault_credential_store = vault.mcp_credential_store(server_name);
    let vault_state_store = vault.mcp_state_store();

    let mut auth_manager = rmcp::transport::AuthorizationManager::new(server_url)
        .await
        .map_err(|e| {
            LabeledError::new(format!(
                "Failed to initialize OAuth for '{server_name}': {e}"
            ))
        })?;

    auth_manager.set_credential_store(vault_credential_store);
    auth_manager.set_state_store(vault_state_store);

    // 8. Resolve OAuth metadata from the server (required before configure_client_id or register_client)
    let resolution = auth_manager.resolve_metadata().await.map_err(|e| {
        LabeledError::new(format!(
            "Failed to discover OAuth metadata for '{server_name}': {e}"
        ))
    })?;
    auth_manager.set_metadata(resolution.metadata);

    // 9. Configure the OAuth client with the provided client_id and optional client_secret
    if let Some(cid) = client_id {
        let redirect_uri = redirect_uri
            .as_deref()
            .map(|uri| uri.to_string())
            .unwrap_or_else(|| format!("http://127.0.0.1:{actual_port}/mcp/oauth/callback"));
        let mut client_config =
            rmcp::transport::auth::OAuthClientConfig::new(cid.clone(), &redirect_uri);
        if let Some(secret) = client_secret {
            client_config = client_config.with_client_secret(secret.clone());
        }
        auth_manager
            .configure_client(client_config)
            .map_err(|e| LabeledError::new(format!("Failed to configure OAuth client: {e}")))?;
    } else {
        // Dynamic client registration
        let redirect_uri = redirect_uri
            .as_deref()
            .map(|uri| uri.to_string())
            .unwrap_or_else(|| format!("http://127.0.0.1:{actual_port}/mcp/oauth/callback"));
        let scopes: Vec<&str> = scope
            .as_deref()
            .map(|s| s.split(' ').collect())
            .unwrap_or_default();
        let scopes_refs: Vec<&str> = scopes.to_vec();
        auth_manager
            .register_client("nu-agent", &redirect_uri, &scopes_refs)
            .await
            .map_err(|e| LabeledError::new(format!("Dynamic client registration failed: {e}")))?;
    }

    // 10. Get the authorization URL
    let scopes: Vec<&str> = scope
        .as_deref()
        .map(|s| s.split(' ').collect())
        .unwrap_or_default();
    let auth_url = auth_manager
        .get_authorization_url(&scopes)
        .await
        .map_err(|e| LabeledError::new(format!("Failed to generate authorization URL: {e}")))?;

    // 11. Open browser to authorization URL
    eprintln!("Opening browser to authenticate with MCP server '{server_name}'...");
    eprintln!("If the browser doesn't open, visit:\n  {auth_url}");
    eprintln!("\nWaiting for callback on port {actual_port} (timeout: 2 minutes)...");
    eprintln!("Press Ctrl-C to cancel.");

    if let Err(e) = open::that(&auth_url) {
        log::warn!("Failed to open browser: {e}");
        eprintln!("Please open the URL manually in your browser.");
    }

    // 12. Wait for callback (2 min timeout)
    // The CSRF token is embedded in the authorization URL as the `state` query parameter.
    // We parse it from the URL to match against the callback server's pending auth.

    // Parse the CSRF token from the authorization URL
    let parsed_url = url::Url::parse(&auth_url)
        .map_err(|e| LabeledError::new(format!("Failed to parse authorization URL: {e}")))?;

    let csrf_token = parsed_url
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.to_string())
        .ok_or_else(|| LabeledError::new("Authorization URL does not contain a state parameter"))?;

    // Register the interrupt handler for ctrl-c cancellation
    let mut cancellation = Cancellation::register(engine)?;

    // Wait for the callback, with ctrl-c cancellation
    let auth_code = tokio::select! {
        result = callback_server.wait_for_callback(&csrf_token, DEFAULT_TIMEOUT_SECS) => {
            result.map_err(|e| LabeledError::new(format!("OAuth callback failed for '{server_name}': {e}")))?
        }
        _ = cancellation.interrupted() => {
            let mut callback_server = callback_server;
            callback_server.stop_if_idle();
            return Err(LabeledError::new("Authentication cancelled by user"));
        }
    };

    // 13. Exchange code for tokens
    let _token_response = auth_manager
        .exchange_code_for_token_with_issuer(
            &auth_code.code,
            &auth_code.state,
            auth_code.issuer.as_deref(),
        )
        .await
        .map_err(|e| {
            LabeledError::new(format!(
                "Failed to exchange authorization code for tokens: {e}"
            ))
        })?;

    // The vault credential adapter persisted the tokens during the exchange.

    // 15. Stop callback server if idle
    // We need a mutable reference to call stop_if_idle
    // callback_server is owned, so we can take it
    let mut callback_server = callback_server;
    callback_server.stop_if_idle();

    eprintln!("Successfully authenticated with MCP server '{server_name}'");
    Ok(Value::string(
        format!("Authenticated with MCP server '{server_name}'"),
        call.head,
    ))
}

fn list_server_names(config: &McpConfig) -> String {
    let names: Vec<&str> = config.mcp.iter().map(|s| s.name.as_str()).collect();
    names.join(", ")
}

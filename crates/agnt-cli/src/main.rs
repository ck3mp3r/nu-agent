//! `agent` — command-line entry point for the agent runtime.

// region:    --- Modules

mod args;
pub mod dispatch;
pub mod error;
pub mod mode;

pub use args::{AgentArgs, UiArgs};

use std::future::Future;
use std::io::{IsTerminal, Write};

use agnt_runtime::conversation::mode_logic::AgentMode;
use clap::{Args, Parser, Subcommand};

// endregion: --- Modules

// region:    --- Types

/// Version string printed by `agent --version`.
///
/// Composed at build time by `build.rs`: the cargo package version plus an
/// optional ` (<short sha>)` suffix.
const VERSION_MESSAGE: &str = env!("AGENT_VERSION_MESSAGE");

/// Command-line interface for the `agent` agent runtime.
#[derive(Debug, Parser)]
#[command(
    name = "agent",
    version = VERSION_MESSAGE,
    about = "Run the agent runtime in TUI, TTY, headless, ACP, or A2A mode",
    long_about = None
)]
pub struct Cli {
    /// Runtime entry point. Omit to run the local agent under `--mode`.
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Prompt for a single turn, or the text this run reads from stdin when it
    /// is piped. A single turn runs in `--mode tty`; the TUI reads its prompts
    /// from its own input pane.
    #[arg(value_name = "PROMPT")]
    pub prompt: Option<String>,

    #[command(flatten)]
    pub ui: UiArgs,

    #[command(flatten)]
    pub args: AgentArgs,
}

/// Runtime mode selected on the command line.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the Agent Client Protocol server over stdio.
    Acp(AcpArgs),
    /// Run the A2A agent server.
    A2a(A2aArgs),
    /// Manage the agent configuration file.
    #[command(subcommand)]
    Config(ConfigCommand),
    /// Manage the local models cache.
    #[command(subcommand)]
    Models(ModelsCommand),
    /// Manage LLM provider credentials.
    #[command(subcommand)]
    Provider(ProviderCommand),
    /// Manage MCP server credentials.
    #[command(subcommand)]
    Mcp(McpCommand),
    /// Manage stored sessions.
    #[command(subcommand)]
    Session(SessionCommand),
}

/// `agent config` subcommands.
#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Generate a starter config.toml from current environment variables.
    Init(ConfigInitArgs),
}

/// Arguments for `agent config init`.
#[derive(Debug, Args)]
pub struct ConfigInitArgs {
    /// Overwrite an existing config.toml.
    #[arg(long)]
    pub force: bool,
}

/// `agent models` subcommands.
#[derive(Debug, Subcommand)]
pub enum ModelsCommand {
    /// Fetch the latest model specs from models.dev and update the local cache.
    Sync,
    /// List available models from the local cache.
    List(ModelsListArgs),
}

/// Arguments for `agent models list`.
#[derive(Debug, Args)]
pub struct ModelsListArgs {
    /// Filter by provider name.
    #[arg(long)]
    pub provider: Option<String>,
}

/// `agent provider` subcommands.
#[derive(Debug, Subcommand)]
pub enum ProviderCommand {
    /// Manage provider authentication.
    #[command(subcommand)]
    Auth(ProviderAuthCommand),
}

/// `agent provider auth` subcommands.
#[derive(Debug, Subcommand)]
pub enum ProviderAuthCommand {
    /// Authenticate with an LLM provider.
    Login(ProviderLoginArgs),
    /// Clear stored credentials for an LLM provider.
    Logout(ProviderLogoutArgs),
    /// Show stored credentials for all LLM providers.
    Status,
}

/// Arguments for `agent provider auth login`.
#[derive(Debug, Args)]
pub struct ProviderLoginArgs {
    /// Provider name (e.g. 'openai', 'anthropic', 'github-copilot').
    pub name: String,

    /// API key to store (alternatively, pipe it via stdin).
    #[arg(long)]
    pub api_key: Option<String>,
}

/// Arguments for `agent provider auth logout`.
#[derive(Debug, Args)]
pub struct ProviderLogoutArgs {
    /// Provider name to clear credentials for.
    pub name: String,
}

/// `agent mcp` subcommands.
#[derive(Debug, Subcommand)]
pub enum McpCommand {
    /// Manage MCP server authentication.
    #[command(subcommand)]
    Auth(McpAuthCommand),
}

/// `agent mcp auth` subcommands.
#[derive(Debug, Subcommand)]
pub enum McpAuthCommand {
    /// Authenticate with an MCP server via OAuth.
    Login(McpLoginArgs),
    /// Clear stored OAuth credentials for an MCP server.
    Logout(McpLogoutArgs),
    /// Show authentication status for all configured MCP servers.
    Status,
}

/// Arguments for `agent mcp auth login`.
#[derive(Debug, Args)]
pub struct McpLoginArgs {
    /// MCP server name to authenticate with.
    pub server: String,
}

/// Arguments for `agent mcp auth logout`.
#[derive(Debug, Args)]
pub struct McpLogoutArgs {
    /// MCP server name to clear credentials for.
    pub server: String,
}

/// `agent session` subcommands.
#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// List all sessions with their statistics.
    List,
    /// Delete a session.
    Clear(SessionIdArgs),
    /// Display full details of a specific session.
    Inspect(SessionIdArgs),
}

/// Arguments for session commands that take a session ID.
#[derive(Debug, Args)]
pub struct SessionIdArgs {
    /// Session ID.
    pub id: String,
}

/// Arguments for the ACP stdio server.
#[derive(Debug, Args)]
pub struct AcpArgs {
    /// Agent whose permissions overlay applies to every session.
    ///
    /// Overrides `agents.default` from config.toml. When omitted, the
    /// configured default agent is used.
    #[arg(long)]
    pub agent: Option<String>,
}

/// Arguments for the A2A agent server.
#[derive(Debug, Args)]
pub struct A2aArgs {
    /// Port to bind the A2A server to (0 = OS-assigned).
    #[arg(long, default_value_t = 0)]
    pub port: u16,

    /// Mesh key for mDNS discovery isolation (defaults to a cwd-derived key).
    #[arg(long)]
    pub mesh_key: Option<String>,

    #[command(flatten)]
    pub ui: UiArgs,
}

// endregion: --- Types

// region:    --- Cli: Impls

impl Cli {
    /// Install the process logger. Its target is this invocation's own.
    ///
    /// `mode` is the execution mode the instance-log policy reads, resolved by
    /// [`Self::instance_log_mode`] before the dispatch resolves its own.
    fn init_logging(&self, mode: Option<AgentMode>) {
        // The level `--log-level` or `RUST_LOG` selects, floored at warn: the file
        // and the ring always receive warn and above. Per-module `RUST_LOG`
        // directives stay in effect.
        let level = match self.args.log_level.as_deref() {
            Some(level) => level.parse().unwrap_or(log::LevelFilter::Info),
            None => environment_level(),
        };

        // `off` is a sink mode: the logger stays at warn so the ring still gathers
        // warn and above, and the file target is silenced instead.
        let (logger_level, silenced) = agnt_runtime::logging::resolved_level(level);

        // The target is mode-aware. A headless run that opted out gets the sink, so
        // the file, the ring and the panic-hook swap never exist for it; every other
        // route gets the instance file as before.
        let target = self.log_target(mode);

        let mut builder =
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
        builder.filter_level(logger_level);

        // Log to a file, never to stderr. The TUI renders on stderr, so stderr log
        // output corrupts the display and reappears on the terminal once the TUI
        // leaves the alternate screen.
        builder.target(env_logger::Target::Pipe(target));
        builder.format_timestamp_millis();
        builder.init();
        agnt_runtime::logging::LogStore::set_process_silenced(silenced);
    }

    /// The role this invocation records in its log's header lines.
    ///
    /// The default route — TUI, TTY, and single-prompt runs — is `Tui`. The ACP and
    /// A2A servers have their own, and the subcommands that run once and exit are
    /// `Run`.
    fn log_role(&self) -> agnt_runtime::logging::LogRole {
        self.command
            .as_ref()
            .map_or(agnt_runtime::logging::LogRole::Tui, Command::log_role)
    }

    /// Whether this invocation writes an instance log file.
    ///
    /// Every route writes one — the file is where a run's own evidence lives —
    /// except the headless A2A worker: a deployed worker's observability is the JSON
    /// log stream and the readiness probe, and a file per pod is a file nothing asked
    /// for. An explicit `--log-level` opts the worker in. The ambient `RUST_LOG` does
    /// not: a manifest that sets it must never make a container write a file by
    /// accident.
    ///
    /// `mode` is the mode the run resolved; it only bears on the A2A route, the one
    /// whose policy reads it.
    fn writes_instance_log(&self, mode: Option<AgentMode>) -> bool {
        let headless_a2a =
            matches!(self.command, Some(Command::A2a(_))) && mode == Some(AgentMode::Headless);
        !headless_a2a || self.args.log_level.is_some()
    }

    /// The execution mode the instance-log policy reads, for the one route it
    /// depends on.
    ///
    /// The logger's target is fixed before the dispatch resolves the mode it
    /// dispatches on, so the A2A route — the only route whose file policy reads a
    /// mode — resolves it here as well. Every other route answers `None` without
    /// reading anything: its policy never consults a mode.
    fn instance_log_mode(&self) -> error::Result<Option<AgentMode>> {
        if !matches!(self.command, Some(Command::A2a(_))) {
            return Ok(None);
        }
        let discovery = agnt_runtime::config::Paths::resolve_for_process(None).map_err(|err| {
            error::Error::Custom(format!("Failed to resolve application paths: {err}"))
        })?;
        let mode = self
            .args
            .resolve_mode(&agnt_runtime::utils::process_env(), &discovery.config_path)?;
        Ok(Some(mode))
    }

    /// The logger's one target: the instance file when this invocation writes one,
    /// and a sink when it does not.
    ///
    /// The sink keeps the logger's level filtering exactly as configured and drops
    /// every record that passes it. A run that opts out opens no file, collects no
    /// old files, keeps no ring, and leaves the default panic hook in place — that
    /// hook prints the panic to stderr, which the container's log stream keeps.
    ///
    /// The box is `env_logger::Target::Pipe`'s own parameter type, so the one
    /// dynamic write target in this entry point is the logger's API, not a seam
    /// this crate opened.
    fn log_target(&self, mode: Option<AgentMode>) -> Box<dyn Write + Send> {
        if self.writes_instance_log(mode) {
            return Box::new(self.start_instance_log());
        }
        Box::new(std::io::sink())
    }

    /// Start the process's one instance log and return the writer that feeds it.
    fn start_instance_log(&self) -> impl Write + use<> {
        // The state tree is readable from the environment at process start, so the
        // instance's log directory resolves here once. The grammar cache is
        // installed after config load instead: its ladder has a `[paths]` level the
        // environment cannot see.
        let store = match agnt_runtime::config::Paths::resolve_for_process(None) {
            Ok(paths) => agnt_runtime::logging::LogStore::open(paths.log_dir),
            Err(_) => agnt_runtime::logging::LogStore::fallback(),
        };
        // The instance's own file: `agent-{name}-{pid}.log` when the run has a name,
        // and `agent-{pid}.log` otherwise. The role travels in the file's header
        // lines, never in its name.
        let identity = agnt_runtime::logging::LogIdentity::new(self.log_role())
            .with_name(self.args.name.clone());
        store.start(&identity)
    }
}

// endregion: --- Cli: Impls

// region:    --- Command: Impls

impl Command {
    /// The log role this subcommand's run records.
    fn log_role(&self) -> agnt_runtime::logging::LogRole {
        use agnt_runtime::logging::LogRole;
        match self {
            Self::Acp(_) => LogRole::Acp,
            Self::A2a(_) => LogRole::A2a,
            Self::Config(_)
            | Self::Models(_)
            | Self::Provider(_)
            | Self::Mcp(_)
            | Self::Session(_) => LogRole::Run,
        }
    }
}

// endregion: --- Command: Impls

fn main() {
    // install_default returns Err(Arc<CryptoProvider>) only when a provider is
    // already installed (e.g. by an embedded runtime) — that is not fatal.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let cli = Cli::parse();
    // The logger's target is fixed before the dispatch resolves the mode it
    // dispatches on, so the one route whose file policy reads a mode resolves it
    // here. A value no mode answers to is a hard error naming its source.
    let mode = match cli.instance_log_mode() {
        Ok(mode) => mode,
        Err(err) => {
            eprintln!("agent: {err}");
            std::process::exit(1);
        }
    };
    cli.init_logging(mode);

    let Cli {
        command,
        prompt,
        ui,
        args,
    } = cli;

    let result = match command {
        // Utility subcommands stay on the main thread. Their sync I/O builds a
        // temporary runtime (reqwest's blocking client), and tokio panics when
        // a runtime is dropped inside an async context.
        Some(Command::Config(cmd)) => cmd.run(),
        Some(Command::Models(cmd)) => cmd.run(),
        Some(Command::Acp(acp)) => block_on(dispatch::run_acp(acp.agent)),
        Some(Command::A2a(a2a)) => block_on(dispatch::run_a2a(&args, &a2a)),
        Some(Command::Provider(cmd)) => block_on(cmd.run()),
        Some(Command::Mcp(cmd)) => block_on(cmd.run()),
        Some(Command::Session(cmd)) => block_on(cmd.run(&args)),
        None => block_on(async {
            // Only the default mode consumes stdin as a prompt; ACP owns
            // stdin as its protocol channel.
            let prompt = resolve_prompt(prompt);
            dispatch::run_agent(&args, prompt, &ui).await
        }),
    };

    // The run is over: append the ring to the log file so the lines a crash or
    // a quit cut short are still on disk.
    agnt_runtime::logging::LogStore::flush_process_ring();

    if let Err(err) = result {
        eprintln!("agent: {err}");
        std::process::exit(1);
    }
}

// region:    --- Support

/// Run `future` to completion on a fresh multi-thread runtime.
///
/// Only the async modes build a runtime. A runtime dropped inside an async
/// context panics, so the sync utility subcommands — whose blocking HTTP
/// client builds its own temporary runtime — never reach this function.
fn block_on<F>(future: F) -> error::Result<()>
where
    F: Future<Output = error::Result<()>>,
{
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| error::Error::Custom(format!("failed to start runtime: {err}")))?;
    runtime.block_on(future)
}

/// Resolve the single-turn prompt from the positional arg or piped stdin.
///
/// Returns `None` when no positional arg is given and stdin is a terminal — no
/// prompt was handed in, so the run is driven by whatever `--mode` names.
fn resolve_prompt(positional: Option<String>) -> Option<String> {
    if positional.is_some() {
        return positional;
    }
    if std::io::stdin().is_terminal() {
        return None;
    }

    use std::io::Read;
    let mut buffer = String::new();
    if std::io::stdin().read_to_string(&mut buffer).is_err() {
        return None;
    }
    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// The global level `RUST_LOG` selects, defaulting to `info`.
fn environment_level() -> log::LevelFilter {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .build()
        .filter()
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/version.rs"]
mod version_test;

#[cfg(test)]
#[path = "../test/cli.rs"]
mod cli_test;

#[cfg(test)]
#[path = "../test/logging.rs"]
mod logging_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../test/integration.rs"]
mod integration_test;

// endregion: --- Tests

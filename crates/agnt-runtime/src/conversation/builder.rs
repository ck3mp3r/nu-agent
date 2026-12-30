mod tool_budget;

use std::path::PathBuf;
use std::sync::Arc;

use crate::bus::Bus;
use crate::config::vault::Vault;
use crate::config::{AgentsConfig, Config};
use crate::error::RuntimeError;
use crate::protocol::agents::load_agents_chain_for_cwd;
use crate::protocol::persona::PersonaSummary;
use crate::protocol::skills::render_available_skills_preamble;
use crate::tools::audit::AuditLogger;
use crate::tools::closure::{ClosureEvaluator, ClosureRegistry, ClosureToolSpec};
use crate::tools::executor::ToolExecutor;
use crate::tools::handler::McpToolRegistry;
use crate::tools::handler::builtin_tool::ToolBudget;
use crate::tools::handler::tree_sitter::GrammarStores;
use crate::tools::mcp::client::McpToolDefinition;
use crate::tools::mcp::config::McpServerConfig;
use crate::tools::mcp::runtime::{
    CONNECT_DEADLINE, McpRuntime, McpServerLifecycle, connect_servers, connecting_projection,
    spawn_mcp_connect,
};
use crate::types::{
    EmptyToolName, ToolAnnotations, ToolDefinition, ToolName, ToolServer, ToolServerHandle,
};
use serde_json::json;

// ── Tool definitions (moved from binary tool_defs.rs) ───────────────────────

/// Built-in tool definitions for file system and HTTP operations.
pub fn builtin_tool_definitions() -> Result<Vec<ToolDefinition>, EmptyToolName> {
    Ok(vec![
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("read")?,
            description: "Read a file and answer by content kind. A text file answers its content with optional line windowing and a version that hashes the returned window — the whole file for a full read — so re-read when you need a different range's token. An image answers kind 'image' with the path, width, height, the byte count and media_type. Anything else answers kind 'unsupported' with a reason.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path, relative to the working directory." },
                    "offset": { "type": "integer", "minimum": 1, "description": "1-based line number of the first line to return; offset 1 is the first line. Optional; omit it to start at the first line. Without limit, returns the lines from this line through the end of the file." },
                    "limit": { "type": "integer", "minimum": 0, "description": "Maximum number of lines to return. Optional; without offset, returns the first n lines. Both combine as a window of at most limit lines starting at offset." }
                },
                "required": ["path"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("edit")?,
            description: "Edit or create files. Use operation.type = 'search_replace' with 'search' and 'replacement' string fields: the search string is matched, so no version is needed. Or use operation.type = 'create' with 'content' field. Use operation.type = 'range' with an 'X-Y' range and the read's `version` as expected_version to rewrite a read window.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path, relative to the working directory." },
                    "mode": { "type": "string", "enum": ["preview", "apply"], "default": "apply" },
                    "expected_version": { "type": "string", "description": "Required for operation.type = 'range': the `version` read returned (hash of the read window). An error for search_replace, which matches the search string instead of a version." },
                    "operation": {
                        "type": "object",
                        "properties": {
                            "type": { "type": "string", "enum": ["search_replace", "create", "range"], "default": "search_replace" },
                            "search": { "type": "string", "description": "Required when type is 'search_replace'" },
                            "replacement": { "type": "string", "description": "Required when type is 'search_replace' or 'range'" },
                            "range": { "type": "string", "description": "Inclusive 1-based line range 'X-Y' to replace; the read window must equal this range — `expected_version` is the `version` token read returned for this exact window" },
                            "match_mode": { "type": "string", "enum": ["literal", "regex"], "default": "literal" },
                            "occurrence": { "type": "string", "enum": ["first", "all"], "default": "first" },
                            "content": { "type": "string", "description": "Full file content (required when type is 'create')" }
                        },
                        "required": ["type"]
                    }
                },
                "required": ["path", "operation"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("skill")?,
            description: "Load skill content by explicit name from local or home skill roots".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" }
                },
                "required": ["name"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("http")?,
            description: "Fetch content from a URL. Returns markdown extracted from HTML pages, \
                preserving structure (headings, lists, links, code blocks, tables). \
                Raw mode returns the unmodified response body. \
                Respects max_length to avoid context overflow.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "URL to fetch"
                    },
                    "mode": {
                        "type": "string",
                        "enum": ["markdown", "raw"],
                        "description": "Response format. markdown (default): converts HTML to markdown. raw: returns body as-is."
                    },
                    "max_length": {
                        "type": "integer",
                        "description": "Maximum response length in characters (default: 12000). Responses are truncated if longer."
                    }
                },
                "required": ["url"]
            }),
        },        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("grep")?,
            description: "Search file contents recursively using a regex pattern. Respects ignore files and skips hidden entries unless include_ignored is true. Returns structured matches with file path, line number, and line content.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "Regex pattern to search for"
                    },
                    "path": {
                        "type": "string",
                        "description": "Directory or file to search, relative to the working directory. Defaults to the working directory."
                    },
                    "glob": {
                        "type": "string",
                        "description": "Optional file glob filter, e.g. '*.rs' or '*.{ts,tsx}'"
                    },
                    "case_insensitive": {
                        "type": "boolean",
                        "description": "If true, match case-insensitively. Default false."
                    },
                    "max_results": {
                        "type": "integer",
                        "description": "Maximum number of matches to return. Default 200."
                    },
                    "include_ignored": {
                        "type": "boolean",
                        "description": "If true, also walk hidden entries (dot-directories, including .git) and entries an ignore file excludes. Default false: both are skipped."
                    }
                },
                "required": ["pattern"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("glob")?,
            description: "Find files matching a glob pattern. Respects ignore files and skips hidden entries unless include_ignored is true. Returns matching file paths relative to the search root. Use patterns like '**/*.rs' or 'src/**/*.{ts,tsx}'.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "Glob pattern, e.g. '**/*.rs' or 'src/**/*.{ts,tsx}'"
                    },
                    "path": {
                        "type": "string",
                        "description": "Directory to search, relative to the working directory. Defaults to the working directory."
                    },
                    "max_results": {
                        "type": "integer",
                        "description": "Maximum number of paths to return. Default 1000."
                    },
                    "include_ignored": {
                        "type": "boolean",
                        "description": "If true, also walk hidden entries (dot-directories, including .git) and entries an ignore file excludes. Default false: both are skipped."
                    }
                },
                "required": ["pattern"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("nu")?,
            description: "Execute a Nushell command in a stateless one-shot process. Returns stdout and stderr as text. Use Nushell syntax ONLY (NOT bash/sh/zsh). Each call is independent — no state preserved between calls. Use pipes to chain commands within a single call. The working directory is already set to the project directory; `cd` has no effect and is never needed.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "Nushell command to execute. Use Nushell syntax ONLY (NOT bash/sh/zsh). Example: 'ls | where type == file | get name'"
                    },
                    "timeout_seconds": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Timeout in seconds. Default 120."
                    }
                },
                "required": ["command"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("ast")?,
            description: "Inspect source code through a tree-sitter grammar. The mode selects the walk: query runs an S-expression query and returns matching captures with positions; nodes lists nodes of one type; refs finds every identifier occurrence of a name; tree dumps the S-expression parse tree; outline lists a file's definitions as a hierarchy with positions; definitions lists those declarations flat with their declaration headers. Requires tree-sitter grammars installed via `tree-sitter` CLI.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["query", "nodes", "refs", "tree", "outline", "definitions"], "description": "Which walk to run. Each mode reads its own required field below." },
                    "path": { "type": "string", "description": "File path, relative to the working directory. query, nodes, refs, outline and definitions also accept a directory and walk it: files are selected by extension for `language`, gitignore is respected, and each result carries its file." },
                    "language": { "type": "string", "description": "Language name (e.g., 'rust', 'go', 'python'). Must match a tree-sitter grammar installed via 'tree-sitter' CLI." },
                    "query": { "type": "string", "description": "Tree-sitter S-expression query string (mode query)." },
                    "captures": { "type": "array", "items": { "type": "string" }, "description": "Capture names to filter results by (mode query)." },
                    "node_type": { "type": "string", "description": "Tree-sitter node type to find, e.g. 'function_item' (mode nodes). Run mode tree to discover valid node types." },
                    "name": { "type": "string", "description": "Symbol name to search for, e.g. 'Config' (mode refs)." },
                    "limit": { "type": "integer", "minimum": 0, "description": "Maximum number of results in this page. Defaults: query 100, nodes 200, refs 100, outline 1000, definitions 1000. The pre-paging name max_matches is accepted; a call that names both keeps limit." },
                    "offset": { "type": "integer", "minimum": 0, "description": "Number of results to skip (0-based: 0 = no skip = first result). Defaults to 0. Result positions display 1-based. Result order: query matches in cursor order, refs occurrences in walk order, nodes in walk order, outline and definitions in pre-order source order. Directory walks report global totals and ignore offset." },
                    "include_text": { "type": "boolean", "description": "Include node text in results. Defaults: query true, nodes false." },
                    "max_depth": { "type": "integer", "description": "Maximum tree depth to dump; deeper nodes show as '...' (mode tree). A bounded dump also shows the parent's field label on each child and the anonymous tokens the unlimited dump omits." }
                },
                "required": ["mode", "path", "language"]
            }),
        },
    ])
}

/// Result of assembling the full tool definition set.
pub struct ToolAssembly {
    pub tool_definitions: Vec<ToolDefinition>,
    pub baseline_tool_definitions: Vec<ToolDefinition>,
    pub available_agents: Vec<PersonaSummary>,
}

/// Assemble the complete set of tool definitions from all sources.
///
/// All tool groups are always registered unconditionally. The permission system
/// (allow/ask/deny) gates actual use at call time — there is no reason to
/// suppress tool registration based on agent topology.
///
/// `peer_tool_definitions` carries the definitions of peer-facing tools the
/// caller has already registered on the tool server; the assembly only appends
/// them.
///
/// Order: closures → builtins → peer tools → MCP
pub(crate) fn assemble_tool_definitions(
    closure_registry: &ClosureRegistry,
    agents_config: &crate::config::AgentsConfig,
    discovered_mcp_tools: &[crate::tools::mcp::client::McpToolDefinition],
    cwd: &std::path::Path,
    agents_dir: &std::path::Path,
    peer_tool_definitions: Vec<ToolDefinition>,
) -> Result<ToolAssembly, EmptyToolName> {
    let mut tool_definitions: Vec<ToolDefinition> = closure_registry
        .names()
        .filter_map(|name| {
            let resolved = closure_registry.get(name)?;
            Some(ToolDefinition::try_from(ClosureToolSpec::new(
                name.as_str(),
                resolved.params.as_slice(),
                None,
            )))
        })
        .collect::<Result<Vec<_>, _>>()?;

    tool_definitions.extend(builtin_tool_definitions()?);
    tool_definitions.extend(peer_tool_definitions);

    let available_agents = {
        use crate::protocol::persona::{FsPersonaResolver, PersonaLister};
        let resolver = FsPersonaResolver::new(
            cwd.to_path_buf(),
            agents_dir.to_path_buf(),
            agents_config.clone(),
        );
        resolver.list_available()
    };

    let mcp_definitions = discovered_mcp_tools
        .iter()
        .map(|tool| {
            Ok(ToolDefinition {
                annotations: ToolAnnotations::default(),
                name: ToolName::new(tool.name.clone())?,
                description: tool
                    .description
                    .clone()
                    .unwrap_or_else(|| format!("MCP tool from server '{}'", tool.server)),
                parameters: tool.parameters.clone().unwrap_or_else(|| {
                    json!({
                        "type": "object",
                        "properties": {
                            "args": {
                                "type": "array",
                                "items": {}
                            }
                        },
                        "required": ["args"]
                    })
                }),
            })
        })
        .collect::<Result<Vec<_>, EmptyToolName>>()?;
    tool_definitions.extend(mcp_definitions);

    // Store baseline for agent switching
    let baseline_tool_definitions = tool_definitions.clone();

    Ok(ToolAssembly {
        tool_definitions,
        baseline_tool_definitions,
        available_agents,
    })
}

// ── Builder ──────────────────────────────────────────────────────────────────

/// Input required to register every tool group on the builder's tool server.
///
/// All binary-level extraction (CLI flags, the plugin's own call record) must be
/// completed before the root hands the builder its inputs. The builder operates
/// entirely on pre-extracted values so that the plugin's call type never
/// enters core.
pub(crate) struct BuildInput<'a> {
    pub closure_registry: &'a ClosureRegistry,
    pub engine: Arc<dyn ClosureEvaluator>,
    pub tool_timeout: std::time::Duration,
    /// Signal bus for tool cancellation and events: the one the builder holds,
    /// handed to it by the composition root.
    pub bus: Bus,
    /// The resolved tool audit log file
    /// ([`Paths::audit_log_path`](crate::config::Paths::audit_log_path)).
    pub audit_log_path: PathBuf,
    /// The grammar stores the AST tools run against, assembled once by the
    /// caller beside [`Paths`](crate::config::Paths).
    pub grammar_stores: Arc<GrammarStores>,
}

/// The MCP state a session composes with, in the shape its root chose.
///
/// A deferred connect leaves its batch on `connect` and projects every
/// configured server as connecting. An eager connect has already run, so
/// `runtime` carries what the session attaches to and the registry holds the
/// tools the connect discovered.
pub struct McpAssembly {
    /// The batch a deferred connect leaves on its channel; `None` when the root
    /// connected eagerly or the config lists no server.
    pub connect: Option<tokio::sync::mpsc::Receiver<McpRuntime>>,
    /// The runtime the session attaches to; `None` when the connect was deferred.
    pub runtime: Option<McpRuntime>,
    /// The registry the session's MCP tools dispatch through.
    pub registry: McpToolRegistry,
    /// The lifecycle rows the surface paints.
    pub lifecycle_projection: Vec<McpServerLifecycle>,
    /// The tools the connect discovered, as the assembly takes them.
    discovered_tools: Vec<McpToolDefinition>,
}

/// Why an eager MCP connect left no usable state.
///
/// The root spells the failure in its own error type: this carries the reason
/// the transport or the registry gave and nothing rendered.
pub enum McpConnectError {
    /// The connect itself failed: every configured server is down with the
    /// reason it gave.
    Connect(String),
    /// The discovered tools could not become the registry the session
    /// dispatches through.
    Registry(String),
}

/// Builder that prepares the shared assembly and registers all agent tools.
///
/// The four roots — the CLI's local and A2A entries, the plugin binary and ACP —
/// create one builder before they assemble a session. It owns the one tool
/// server every tool registers into, the tool-result byte budget the config
/// resolves to, and the assembly steps the four share: the MCP registry path,
/// the tool definitions, and the cached preamble.
///
/// It owns tool registration and multi-agent wiring, so the binary constructs
/// no `OrchestratorState` and calls no `adapt_closures`: the layer boundary
/// holds at the builder.
///
/// The session's signal bus is the root's own: the root hands the one `Bus` it
/// created to the builder, which holds it and spells the build input from it.
pub struct AgentRuntimeBuilder {
    tool_server_handle: ToolServerHandle,
    budget: ToolBudget,
    cwd: PathBuf,
    agents_dir: PathBuf,
    bus: Bus,
}

impl AgentRuntimeBuilder {
    /// Create the one tool server every tool registers into, take the
    /// tool budget handle the config resolves to, and hold the composition
    /// root's signal bus.
    pub fn new(config: &Config, cwd: PathBuf, agents_dir: PathBuf, bus: Bus) -> Self {
        Self {
            tool_server_handle: ToolServer::new().run(),
            budget: ToolBudget::from_config(config),
            cwd,
            agents_dir,
            bus,
        }
    }

    /// The one tool server every tool registers into.
    pub fn tool_server_handle(&self) -> &ToolServerHandle {
        &self.tool_server_handle
    }

    /// The tool-result byte budget the config resolves to.
    pub fn max_tool_result_bytes(&self) -> usize {
        self.budget
            .text_bytes
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Register one built-in tool on this builder's tool server.
    ///
    /// The tool holds a clone of the builder's budget handle and reads it on
    /// every call, so a later write to the handle reaches the next call.
    pub async fn register_builtin(
        &self,
        def: ToolDefinition,
        cwd: PathBuf,
        cancel: &agnt_kernel::bus::CancelTx,
        grammar_stores: Arc<GrammarStores>,
    ) {
        crate::tools::handler::builtin_tool::register_builtin(
            def,
            cwd,
            self.budget.clone(),
            cancel,
            grammar_stores,
            &self.tool_server_handle,
        )
        .await;
    }

    /// Spawn the MCP connect off the startup path.
    ///
    /// The session composes with no MCP runtime, an empty registry and a
    /// projection that seeds every configured server as connecting; the batch
    /// rides out of here on its channel and joins the session before the first
    /// turn. No configured server means no spawn at all.
    pub fn defer_mcp(
        &self,
        servers: &[McpServerConfig],
        vault: Option<&Arc<Vault>>,
    ) -> McpAssembly {
        let connect = spawn_mcp_connect(
            &self.tool_server_handle,
            servers,
            Some(self.cwd.as_path()),
            self.max_tool_result_bytes(),
            vault,
        );
        McpAssembly {
            connect,
            runtime: None,
            registry: McpToolRegistry::empty(),
            lifecycle_projection: connecting_projection(servers),
            discovered_tools: Vec::new(),
        }
    }

    /// Connect the configured MCP servers before the session composes.
    ///
    /// No configured server means no connect at all: the session carries no MCP
    /// runtime and the registry stays empty.
    pub async fn connect_mcp(
        &self,
        servers: &[McpServerConfig],
        vault: Option<&Arc<Vault>>,
    ) -> Result<McpAssembly, McpConnectError> {
        let runtime = if servers.is_empty() {
            None
        } else {
            Some(
                connect_servers(
                    &self.tool_server_handle,
                    servers,
                    Some(self.cwd.as_path()),
                    self.max_tool_result_bytes(),
                    vault,
                    CONNECT_DEADLINE,
                )
                .await
                .map_err(McpConnectError::Connect)?,
            )
        };
        let discovered_tools = runtime
            .as_ref()
            .map(|runtime| runtime.discovered_tools().to_vec())
            .unwrap_or_default();
        let lifecycle_projection = runtime
            .as_ref()
            .map(|runtime| runtime.lifecycle_projection(servers))
            .unwrap_or_default();
        let registry = McpToolRegistry::from_tools(discovered_tools.clone())
            .map_err(McpConnectError::Registry)?;
        Ok(McpAssembly {
            connect: None,
            runtime,
            registry,
            lifecycle_projection,
            discovered_tools,
        })
    }

    /// Assemble the session's tool definitions from every source.
    ///
    /// `peer_tool_definitions` carries the definitions of the peer-facing tools
    /// the root registered on the tool server; the assembly only appends them.
    pub fn assemble(
        &self,
        mcp: &McpAssembly,
        closure_registry: &ClosureRegistry,
        agents_config: &AgentsConfig,
        peer_tool_definitions: Vec<ToolDefinition>,
    ) -> Result<ToolAssembly, String> {
        assemble_tool_definitions(
            closure_registry,
            agents_config,
            &mcp.discovered_tools,
            &self.cwd,
            &self.agents_dir,
            peer_tool_definitions,
        )
        .map_err(|e| e.to_string())
    }

    /// Cache the preamble components once at startup — loaded once, reused every
    /// turn — and answer `(cached_agents_chain, cached_available_skills)`.
    ///
    /// The user-level `AGENTS.md` comes from the builder's agents directory, the
    /// resolved persona directory; the cwd and `HOME` candidates are unchanged.
    /// This is the one place the warnings an `AGENTS.md` load leaves are logged,
    /// so each one is logged once per startup whichever root runs.
    pub fn preamble_cache(&self) -> (Option<String>, Option<String>) {
        let loaded_agents_result = load_agents_chain_for_cwd(&self.cwd, Some(&self.agents_dir));

        for warning in &loaded_agents_result.warnings {
            log::warn!("AGENTS.md load warning: {}", warning);
        }

        let cached_available_skills = render_available_skills_preamble(&self.cwd);

        (loaded_agents_result.merged_chain, cached_available_skills)
    }

    /// Register all tools and wire multi-agent infrastructure.
    ///
    /// The root names the inputs it holds; the builder spells the `BuildInput`
    /// from them and from the bus it holds.
    pub async fn build(
        &self,
        closure_registry: &ClosureRegistry,
        engine: Arc<dyn ClosureEvaluator>,
        tool_timeout: std::time::Duration,
        audit_log_path: PathBuf,
        grammar_stores: Arc<GrammarStores>,
    ) -> Result<(), RuntimeError> {
        use crate::hook::adapter::closure::adapt_closures;

        let input = BuildInput {
            closure_registry,
            engine,
            tool_timeout,
            bus: self.bus.clone(),
            audit_log_path,
            grammar_stores,
        };

        let BuildInput {
            closure_registry,
            engine,
            tool_timeout,
            bus,
            audit_log_path,
            grammar_stores,
        } = input;

        let tool_server_handle = &self.tool_server_handle;
        let cwd = self.cwd.clone();

        // Create the audit log directory ONCE before the prompt loop
        if let Some(log_dir) = audit_log_path.parent() {
            std::fs::create_dir_all(log_dir).map_err(|e| {
                RuntimeError::Custom(format!("Failed to create audit log directory: {e}"))
            })?;
        }

        let audit_logger = Arc::new(AuditLogger::new(audit_log_path));
        let tool_executor = ToolExecutor::new(engine, audit_logger, tool_timeout);

        // Register closure tools with the ToolServer
        let closure_tools = adapt_closures(
            closure_registry,
            Arc::new(tool_executor.clone()),
            self.budget.clone(),
        )
        .map_err(|e| RuntimeError::labeled("Invalid closure tool name", e.to_string()))?;

        for tool in closure_tools {
            tool_server_handle.add_dynamic_tool(tool);
        }

        // All tool groups are always registered. The permission system gates actual use.
        let builtin_defs = builtin_tool_definitions()
            .map_err(|e| RuntimeError::labeled("Invalid builtin tool name", e.to_string()))?;

        for def in builtin_defs {
            self.register_builtin(def, cwd.clone(), bus.cancel(), Arc::clone(&grammar_stores))
                .await;
        }

        Ok(())
    }
}

#[cfg(test)]
#[path = "../../test/conversation/builder.rs"]
mod builder_test;

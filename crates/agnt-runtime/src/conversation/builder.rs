use std::path::PathBuf;
use std::sync::Arc;

use nu_protocol::{LabeledError, Span};

use crate::bus::Bus;
use crate::protocol::persona::PersonaSummary;
use crate::tools::audit::AuditLogger;
use crate::tools::closure::{ClosureEvaluator, ClosureRegistry, ClosureToolSpec};
use crate::tools::executor::ToolExecutor;
use crate::tools::handler::tree_sitter::GrammarStores;
use crate::types::{EmptyToolName, ToolAnnotations, ToolDefinition, ToolName};
use rig::tool::server::ToolServerHandle;
use serde_json::json;

// ── Tool definitions (moved from binary tool_defs.rs) ───────────────────────

/// Built-in tool definitions for file system and HTTP operations.
pub fn builtin_tool_definitions() -> Result<Vec<ToolDefinition>, EmptyToolName> {
    Ok(vec![
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("read")?,
            description: "Read file content with optional line windowing and return content/version metadata. version hashes the returned window — for a full read, the whole file — so re-read when you need a different range's token.".to_string(),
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
            description: "Search file contents recursively using a regex pattern. Respects .gitignore. Returns structured matches with file path, line number, and line content.".to_string(),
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
                    }
                },
                "required": ["pattern"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("glob")?,
            description: "Find files matching a glob pattern. Respects .gitignore. Returns matching file paths relative to the search root. Use patterns like '**/*.rs' or 'src/**/*.{ts,tsx}'.".to_string(),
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
/// Tool definitions available to any agent that can send messages.
pub fn messaging_tool_definitions() -> Result<Vec<ToolDefinition>, EmptyToolName> {
    Ok(vec![ToolDefinition {
        annotations: ToolAnnotations::default(),
        name: ToolName::new("send_message")?,
        description: "Send a message to another agent. Messages are delivered as conversation turns to the target agent. \
                       Use the agent names provided in your task instructions — you know your own name and your \
                       --parent-name at birth. The response comes back asynchronously as a new conversation turn.".to_string(),
        parameters: json!({
            "type": "object",
            "properties": {
                "to": { "type": "string", "description": "Target agent name" },
                "message": { "type": "string", "description": "Message content" },
                "kind": {
                    "type": "string",
                    "description": "Message type: 'message' (generic/informational, default), 'task' (task assignment), 'completion' (task results), 'question' (blocked, needs decision)",
                    "enum": ["message", "task", "completion", "question"],
                    "default": "message"
                }
            },
            "required": ["to", "message"]
        }),
    }])
}

/// Tool definitions for orchestrator agents that can spawn sub-agents.
pub fn orchestrator_tool_definitions(
    available_agents: &[PersonaSummary],
) -> Result<Vec<ToolDefinition>, EmptyToolName> {
    let description = if available_agents.is_empty() {
        "Spawn a new agent in a tmux pane. No agent personas found. Create .agents/<name>.md files to define agents.".to_string()
    } else {
        let mut desc = String::from(
            "Spawn a new agent in a tmux pane (in a window called \"agents\"). \
             Communicate with spawned agents via `send_message`. \
             The user can also interact directly with spawned agent panes.\n\n\
             Available agents:\n",
        );
        for agent in available_agents {
            desc.push_str(&format!("- {}", agent.name));
            if let Some(d) = &agent.description {
                desc.push_str(&format!(": {d}"));
            }
            desc.push('\n');
        }
        desc
    };

    Ok(vec![
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("spawn_agent")?,
            description,
            parameters: json!({
                "type": "object",
                "properties": {
                    "agent": { "type": "string", "description": "Persona name (loads .agents/<name>.md)" },
                    "name": { "type": "string", "description": "Instance identity (optional, defaults to agent-N)" }
                },
                "required": ["agent"]
            }),
        },
        ToolDefinition {
            annotations: ToolAnnotations::default(),
            name: ToolName::new("terminate_agent")?,
            description:
                "Terminate a running sub-agent by name. Kills its tmux pane and deregisters it."
                    .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Agent name to terminate" }
                },
                "required": ["name"]
            }),
        },
    ])
}

/// Tool definitions available only to orchestrator agents that can list peers.
pub fn list_agents_tool_definitions() -> Result<Vec<ToolDefinition>, EmptyToolName> {
    Ok(vec![ToolDefinition {
        annotations: ToolAnnotations::default(),
        name: ToolName::new("list_agents")?,
        description: "List all connected agents and their names".to_string(),
        parameters: json!({
            "type": "object",
            "properties": {},
        }),
    }])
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
pub fn assemble_tool_definitions(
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
    // Old mailbox tools removed in favour of A2A:
    // tool_definitions.extend(messaging_tool_definitions());    // send_message
    // tool_definitions.extend(list_agents_tool_definitions());  // list_agents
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
    // Old orchestrator tools removed in favour of A2A:
    // tool_definitions.extend(orchestrator_tool_definitions(&available_agents));  // spawn_agent, terminate_agent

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

/// Input required to build and register agent tools.
///
/// All binary-level extraction (CLI flags, EvaluatedCall parsing) must be
/// completed before constructing this struct. The builder operates entirely on
/// pre-extracted values so that `nu_plugin::EvaluatedCall` never enters core.
pub struct BuildInput<'a> {
    pub tool_server_handle: &'a ToolServerHandle,
    pub closure_registry: &'a ClosureRegistry,
    pub cwd: PathBuf,
    pub engine: Arc<dyn ClosureEvaluator>,
    /// Span used for error labels (call.head in the binary).
    pub span: Span,
    pub tool_timeout: std::time::Duration,
    pub session: Option<&'a mut crate::session::Session>,
    pub max_tool_result_bytes: usize,
    /// Signal bus for tool cancellation and events.
    pub bus: Bus,
    /// The resolved tool audit log file
    /// ([`Paths::audit_log_path`](crate::config::Paths::audit_log_path)).
    pub audit_log_path: PathBuf,
    /// The grammar stores the AST tools run against, assembled once by the
    /// caller beside [`Paths`](crate::config::Paths).
    pub grammar_stores: Arc<GrammarStores>,
}

/// Builder that registers all agent tools and wires multi-agent infrastructure.
///
/// Absorbs the registration logic that was previously in the binary's
/// `register_tools` function, eliminating the layering violation where the
/// binary directly constructed `OrchestratorState` and called `adapt_closures`.
pub struct AgentRuntimeBuilder<'a> {
    input: BuildInput<'a>,
}

impl<'a> AgentRuntimeBuilder<'a> {
    pub fn new(input: BuildInput<'a>) -> Self {
        Self { input }
    }

    /// Register all tools and wire multi-agent infrastructure.
    pub async fn build(self) -> Result<(), LabeledError> {
        use crate::hook::adapter::closure::adapt_closures;

        let BuildInput {
            tool_server_handle,
            closure_registry,
            cwd,
            engine,
            span,
            tool_timeout,
            session: _,
            max_tool_result_bytes,
            bus,
            audit_log_path,
            grammar_stores,
        } = self.input;

        // Create the audit log directory ONCE before the prompt loop
        if let Some(log_dir) = audit_log_path.parent() {
            std::fs::create_dir_all(log_dir).map_err(|e| {
                LabeledError::new(format!("Failed to create audit log directory: {e}"))
            })?;
        }

        let audit_logger = Arc::new(AuditLogger::new(audit_log_path));
        let tool_executor = ToolExecutor::new(engine, audit_logger, tool_timeout);

        // Register closure tools with the ToolServer
        let closure_tools = adapt_closures(
            closure_registry,
            Arc::new(tool_executor.clone()),
            span,
            max_tool_result_bytes,
        )
        .map_err(|e| {
            LabeledError::new("Invalid closure tool name").with_label(e.to_string(), span)
        })?;

        for tool in closure_tools {
            tool_server_handle.add_dynamic_tool(tool);
        }

        // All tool groups are always registered. The permission system gates actual use.
        let builtin_defs = builtin_tool_definitions().map_err(|e| {
            LabeledError::new("Invalid builtin tool name").with_label(e.to_string(), span)
        })?;

        for def in builtin_defs {
            crate::tools::handler::builtin_tool::register_builtin(
                def,
                cwd.clone(),
                max_tool_result_bytes,
                bus.cancel(),
                Arc::clone(&grammar_stores),
                tool_server_handle,
            )
            .await;
        }

        Ok(())
    }
}

#[cfg(test)]
#[path = "../../test/conversation/builder.rs"]
mod builder_test;

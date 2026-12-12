use nu_plugin::{EngineInterface, EvaluatedCall, PluginCommand, SimplePluginCommand};
use nu_protocol::{Category, Example, LabeledError, Signature, Type, Value};

use crate::plugin::AgentPlugin;

// region:    --- Types

pub struct Agent;

// endregion: --- Types

impl Default for Agent {
    fn default() -> Self {
        Self
    }
}

impl SimplePluginCommand for Agent {
    type Plugin = AgentPlugin;

    fn name(&self) -> &str {
        "agent"
    }

    fn description(&self) -> &str {
        "Send a prompt to an AI agent and get a structured response"
    }

    fn extra_description(&self) -> &str {
        "Pipe a prompt string to agent.

Provider/model selection via --model provider/model or plugin config.
Supported providers: github-copilot, openai, anthropic, ollama

Session persistence via --session allows resuming conversations across invocations.

Tool closures via --tools enable custom Nushell functions as LLM tools.

Permissions overlay via --permissions controls authorization for tool calls.

Agent personas via --agent loads instructions from:
  - .agents/<name>.md (project-local)
  - $XDG_CONFIG_HOME/nu-agent/agents/<name>.md (global, usually ~/.config/nu-agent/agents/)
Use --name to set multi-agent identity (defaults to persona name).

Persona file front matter (optional YAML):
  name: <string>                # Agent identity (overridden by --name)
  description: <string>         # Persona summary
  model: <provider/model[#level]> # Default model (overridden by --model)
  permissions: <record>         # Authorization overlay (overridden by --permissions)

CLI flags override front matter values. Front matter overrides plugin config."
    }

    fn search_terms(&self) -> Vec<&str> {
        vec![
            "ai",
            "llm",
            "chat",
            "copilot",
            "openai",
            "anthropic",
            "ollama",
            "prompt",
            "agent",
            "persona",
            "tools",
        ]
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![
            Example {
                description: "Send a prompt via pipe",
                example: r#""explain this error" | agent"#,
                result: None,
            },
            Example {
                description: "Use a specific model",
                example: r#""summarize" | agent --model openai/gpt-4o"#,
                result: None,
            },
            Example {
                description: "Use a model at a reasoning level",
                example: r#""think it through" | agent --model copilot/gemini-4-hydrogen#high"#,
                result: None,
            },
            Example {
                description: "Resume a named session",
                example: "agent --session my-project",
                result: None,
            },
            Example {
                description: "Pass custom tool closures",
                example: r#""list files" | agent --tools { list_files: {|| ls | get name} }"#,
                result: None,
            },
            Example {
                description: "Auto-approve all tool calls",
                example: r#""fix the tests" | agent --permissions { default: allow }"#,
                result: None,
            },
            Example {
                description: "Use an agent persona",
                example: r#""implement the feature" | agent --agent coder"#,
                result: None,
            },
            Example {
                description: "Use persona with model override",
                example: r#""research this topic" | agent --agent researcher --model anthropic/claude-sonnet-4-20250514"#,
                result: None,
            },
        ]
    }

    fn signature(&self) -> Signature {
        Signature::build(PluginCommand::name(self))
            .input_output_types(vec![
                (Type::Nothing, Type::Nothing),
                (Type::Nothing, Type::Record(vec![].into())),
                (Type::String, Type::Record(vec![].into())),
                (Type::Record(vec![].into()), Type::Record(vec![].into())),
            ])
            .category(Category::Experimental)
            .named(
                "model",
                nu_protocol::SyntaxShape::String,
                "Model to use in provider/model format, with an optional #level suffix \
                 selecting the reasoning effort ('none' turns reasoning off), \
                 e.g. 'openai/gpt-4' or 'copilot/gemini-4-hydrogen#high'",
                Some('m'),
            )
            .named(
                "api-key",
                nu_protocol::SyntaxShape::String,
                "API key override for the provider",
                None,
            )
            .named(
                "base-url",
                nu_protocol::SyntaxShape::String,
                "Custom API endpoint URL",
                None,
            )
            .named(
                "temperature",
                nu_protocol::SyntaxShape::Number,
                "Sampling temperature (0.0 to 2.0)",
                None,
            )
            .named(
                "max-context-tokens",
                nu_protocol::SyntaxShape::Int,
                "Maximum context window size (input + output)",
                None,
            )
            .named(
                "max-output-tokens",
                nu_protocol::SyntaxShape::Int,
                "Maximum output tokens",
                None,
            )
            .named(
                "max-turns",
                nu_protocol::SyntaxShape::Int,
                "Maximum tool calling turns",
                None,
            )
            .named(
                "on-prompt-budget-tokens",
                nu_protocol::SyntaxShape::Int,
                "Token budget the plugins' on_prompt augmentation may fill (default: 4096)",
                None,
            )
            .named(
                "plugin-path",
                nu_protocol::SyntaxShape::String,
                "Directory holding the session's plugins (default: the config directory's plugins subdirectory)",
                None,
            )
            .named(
                "tools",
                 nu_protocol::SyntaxShape::Record(vec![].into()),
                "Record of tool closures: {name: closure, ...}",
                None,
            )
            .named(
                "permissions",
                nu_protocol::SyntaxShape::Record(vec![].into()),
                "Structured permissions overlay record for this run",
                None,
            )
            .named(
                "tool-timeout",
                nu_protocol::SyntaxShape::Duration,
                "Timeout for tool execution (default: 30sec)",
                Some('t'),
            )
            .named(
                "session",
                nu_protocol::SyntaxShape::String,
                "Session ID to use (auto-creates if doesn't exist)",
                None,
            )
            .named(
                "repetition-guard",
                nu_protocol::SyntaxShape::String,
                "Enable/disable repetition guard (on/off)",
                None,
            )
            .switch(
                "verbose",
                "Increase UX detail; repeat for more detail (-v, -vv, -vvv)",
                Some('v'),
            )
            .switch(
                "quiet",
                "Suppress non-essential UX progress output",
                Some('q'),
            )
            .named(
                "log-level",
                nu_protocol::SyntaxShape::String,
                "Log level for file-based logging (error|warn|info|debug|trace|off). Writes each instance's own file in $XDG_STATE_HOME/nu-agent/logs/; `off` keeps the ring, so a quit dump still lands.",
                None,
            )
            .named(
                "agent",
                nu_protocol::SyntaxShape::String,
                "Agent persona name (loads .agents/<name>.md)",
                None,
            )
            .named(
                "name",
                nu_protocol::SyntaxShape::String,
                "Agent instance identity for multi-agent messaging",
                None,
            )
            .named(
                "parent-name",
                nu_protocol::SyntaxShape::String,
                "Parent agent name for sub-agent reporting (internal)",
                None,
            )
            .named(
                "store",
                nu_protocol::SyntaxShape::String,
                "Session store backend: sqlite|memory",
                None,
            )
    }

    fn run(
        &self,
        plugin: &AgentPlugin,
        engine: &EngineInterface,
        call: &EvaluatedCall,
        input: &Value,
    ) -> Result<Value, LabeledError> {
        super::run_command::run_command(self, plugin, engine, call, input)
    }
}

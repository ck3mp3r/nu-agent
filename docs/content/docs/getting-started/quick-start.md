+++
title = "Quick Start"
description = "Configure a model and make your first run."
weight = 1
draft = false
template = "docs/page.html"

[extra]
toc = true
+++

## Configure a model

Generate a starter config from your environment:

```bash
agent config init          # creates config.toml (errors if it already exists)
agent config init --force  # overwrite an existing config.toml
```

`agent config init` scans for `OPENAI_API_KEY` / `ANTHROPIC_API_KEY` and any
`AGENT_*` overrides, and writes a `config.toml` reflecting them. The file lives
at `{config base}/nu-agent/config.toml` — `~/.config/nu-agent/config.toml` by
default; a debug build reads `nu-agent-dev/` instead.

Then edit the file and set a model. Two blocks are enough to run against a
local Ollama server:

```toml
[models.default]
model = "ollama/gemma4:31b"

[providers.ollama]
base_url = "http://127.0.0.1:11434"
```

## First run

Start the TUI:

```nu
agent
```

A single-turn run is a `--mode tty` run, so pipe the prompt and name the mode:

```nu
"explain this repo" | agent --mode tty
```

The `tty` mode needs the cargo feature `tty`: build it with `cargo build -p agnt-cli --features tty`.

The `tty` mode is experimental. Its surface and behavior can change in any release.

The input can be a plain string, or a record with `prompt` and an optional
`context`:

```nu
{ prompt: "Summarize", context: "short bullets" } | agent --mode tty
```

## Common flags

```nu
# Override the model for one call
"quick answer" | agent --mode tty --model "ollama/gemma4:31b"

# Quiet mode (suppress non-essential progress UX)
"debug this" | agent --mode tty --quiet

# Progressive verbosity on the plain-text surface
"debug this" | agent --mode tty -v
"debug this" | agent --mode tty -vv
"debug this" | agent --mode tty -vvv

# Load a persona for instructions and configuration
"implement the feature" | agent --mode tty --agent coder
```

## What's next?

- [Usage](@/docs/user/usage.md) — the full command surface: sessions, permissions, and the TUI.
- [Configuration](@/docs/user/configuration.md) — config.toml, secret storage, the models cache, and precedence.
- [MCP](@/docs/integration/mcp.md) — wire nu-agent to MCP servers for extra tools.

+++
title = "Configuration"
weight = 2
draft = false
template = "docs/page.html"

[extra]
toc = true
+++

`nu-agent` uses a **TOML config file** as its sole source of configuration. The Nushell plugin record is no longer supported — all configuration lives in `config.toml`.

Configuration is organised around three files. Each one lives in its tree's app directory: by default `{XDG base}/nu-agent/`, or `{XDG base}/nu-agent-dev/` in a debug build. An override re-roots the base and the app directory moves with it — see [Paths](#paths).

| File | Location | Purpose |
|------|----------|---------|
| `config.toml` | `{config base}/nu-agent/config.toml` | Main configuration: models, providers, MCP, compaction, agents, session store |
| `.env` | `{config base}/nu-agent/.env` and `./.env` | Optional environment variables (see [Secret Storage](#2-secret-storage)) |
| `models.json` | `{data base}/nu-agent/models.json` | Local cache of the `models.dev` database |

> On macOS/Linux the XDG defaults are `~/.config`, `~/.local/share`, and `~/.cache`. If `XDG_CONFIG_HOME`/`XDG_DATA_HOME` are set they take precedence, and `NU_AGENT_CONFIG_HOME`/`NU_AGENT_DATA_HOME` take precedence over those. Every base, and the `nu-agent` segment, is described under [Paths](#paths).

## 1. config.toml

### Location

`{config base}/nu-agent/config.toml` — `$XDG_CONFIG_HOME/nu-agent/config.toml` by default. `NU_AGENT_CONFIG_HOME` re-roots the whole config tree, and a debug build uses `nu-agent-dev` as the app directory. See [Paths](#paths) for the full ladder.

If the file does not exist, `nu-agent` uses built-in defaults (plus environment-variable fallbacks — see [Environment Variable Fallback](#environment-variable-fallback)). It is **not** an error for the file to be absent.

Generate a starter config from your current environment with:

```sh
agent config init          # creates config.toml (errors if it already exists)
agent config init --force  # overwrite an existing config.toml
```

`agent config init` writes a starter file from a built-in template. It never writes a secret: store keys with `agent provider auth login <name>`. When both `AGENT_PROVIDER` and `AGENT_MODEL` are set, it writes that model as the `[models.default]` line and leaves the rest of the file commented out.

### Top-level structure

```toml
[models.default]
model = "openai/gpt-4o"

[providers.openai]
api_key = "store:openai"

[providers.openai.models.gpt-4o]

[compaction]
enabled = true
reserve_tokens = 16384
keep_recent_tokens = 20000

[agents]
planner_enabled = true
maker_enabled = true
default = "planner"
```

Top-level sections:

- `[models.<role>]` — per-role model configuration (at least `models.default`)
- `[providers.<name>]` — provider definitions
- `[compaction]` — conversation compaction settings (optional)
- `[agents]` — built-in persona availability (optional)
- `[session_store]` — session store backend (optional)
- `[permissions]` — tool execution policy (optional, see [Permissions](#permissions))
- `[mcp]` — MCP server definitions (optional, see [MCP Servers](#mcp-servers))
- `[paths]` — base-directory overrides for the data, cache, and state trees (optional, see [Paths](#paths))
- `a2a_enabled` — reported to plugins as `a2a-enabled` by `agent-config`
  (default: `false`); the key switches nothing on, see [A2A](#a2a)
- `mode` — execution mode the run starts in (optional, see [Execution mode](#execution-mode))
- `theme` — default TUI theme (optional, see [Theme](#theme))
- `clipboard_mode` — clipboard backend the transcript copy writes through
  (optional, see [Clipboard](#clipboard))
- `highlight_languages` — languages the transcript renderer highlights (optional,
  see [Highlight languages](#highlight-languages))
- `[plugins]` — the directory the session discovers its plugins in, and the
  handler deadline (optional, see [Plugins](#plugins))
- `on_prompt_budget_tokens` — token budget the plugins' `on_prompt` augmentation may fill
  (optional, default `4096`, see [`on_prompt` budget](#on-prompt-budget))
- `cmd_timeout_secs` — timeout in seconds for a `cmd:` reference (optional, see [`cmd:` reference syntax](#cmd-reference-syntax))

An unknown top-level key is ignored at parse time, so a typo in one of the keys above overrides nothing. An unknown key inside `[paths]`, `[plugins]`, `[session_store]`, or `[compaction]` is a hard parse error.

#### Execution mode

The `mode` key sets the surface the run starts in when neither `--mode` nor
`AGENT_MODE` names one. Valid values are `tui` (full-screen), `tty` (plain-text
prompt), and `headless` (the standing A2A log, served by `agent a2a`):

```toml
mode = "tty"
```

Precedence, highest first: `--mode` > `AGENT_MODE` > `mode` in `config.toml` >
the built-in `tui`. An empty `AGENT_MODE` counts as unset. A value no mode
answers to is a hard error that names its source: the key, with the line it sits
on, or the variable.

The `tty` mode needs the cargo feature `tty`: build it with `cargo build -p agnt-cli --features tty`.

The `tty` mode is experimental. Its surface and behavior can change in any release.

#### `on_prompt` budget

A plugin that declares the `on_prompt` capability adds a turn-scoped section
to every turn's prompt: the composed text rides the turn's user message, ahead
of the prompt, never the system block. `on_prompt_budget_tokens` caps the
composed augmentation in tokens; four characters count as one token. See
[Plugins](@/docs/user/plugins.md) for the handler that composes it.

```toml
on_prompt_budget_tokens = 4096
```

Precedence, highest first: `--on-prompt-budget-tokens` >
`AGENT_ON_PROMPT_BUDGET_TOKENS` > `on_prompt_budget_tokens` in `config.toml` >
the built-in default `4096`. An augmentation that would cross the budget is cut
at it, and no handler declared after it runs. A handler that fails is logged and
skipped, so the turn continues with the prompt the other handlers composed.

#### Paths

Every path `nu-agent` touches follows one 4-level ladder per tree, most specific
first:

| Tree | Env override | `[paths]` key | XDG env | Default under `$HOME` |
|------|--------------|---------------|---------|------------------------|
| config | `NU_AGENT_CONFIG_HOME` | — | `XDG_CONFIG_HOME` | `~/.config` |
| data | `NU_AGENT_DATA_HOME` | `data_home` | `XDG_DATA_HOME` | `~/.local/share` |
| cache | `NU_AGENT_CACHE_HOME` | `cache_home` | `XDG_CACHE_HOME` | `~/.cache` |
| state | `NU_AGENT_STATE_HOME` | `state_home` | `XDG_STATE_HOME` | `~/.local/state` |

The ladder precedence is `NU_AGENT_<X>_HOME` > `[paths].<x>_home` >
`XDG_<X>_HOME` > the XDG default under `$HOME`.

```toml
[paths]
data_home = "/srv/nu-agent/data"
cache_home = "~/.cache/nu-agent"
state_home = "/var/log/nu-agent"
```

The block has exactly three keys: `data_home`, `cache_home`, `state_home`. Rules:

- **No file pins.** An override re-roots its whole tree: the tree keeps the
  `{APP_DIR_NAME}/<tail>` substructure, so `config.toml`, `.env`, `agents/`,
  `logs/`, `sessions.db`, `tool_audit.log`, `secrets.json`,
  `models.json`, and `theme.json` all move with their tree. There is no per-file
  override.
- **The config tree has no `[paths]` key.** The file that would hold it is the
  file the ladder has to find first, so the config tree is re-rooted only by
  `NU_AGENT_CONFIG_HOME` or an XDG level.
- **One carve-out: the grammar cache.** The tree-sitter grammar cache lives at
  `{cache base}/tree-sitter/` — no `{APP_DIR_NAME}` segment and no `-dev` split —
  because the `tree-sitter` CLI shares that layout. Its base still follows the
  cache ladder; see [Cache path](#cache-path).
- **Relative values are rejected at every level.** Env values and `[paths]`
  values must be absolute or start with `~`; a relative `[paths]` value is an
  error at parse time naming the field, and a relative `NU_AGENT_*_HOME` value is
  an error during resolution naming the variable. `XDG_*` variables keep their
  standard semantics.
- **Unknown `[paths]` keys are rejected at parse time.** A key the block does not
  define is a hard error that names the key, so a stale key can never silently
  override nothing.
- **`~` expands to `$HOME`.** Only a leading `~` or `~/` expands. An empty value
  counts as absent at both override levels, and resolution never creates a
  directory: the first consumer that writes there creates it.
- **Resolve once, inject.** Paths are resolved once at startup by
  `Paths::resolve_for_process`, and consumers receive the resolved values — no
  point-of-use XDG resolution.
- **The `-dev` split.** `APP_DIR_NAME` is `nu-agent-dev` in debug builds and
  `nu-agent` in release builds. The split applies to every derived path,
  including the config file's app directory: `.env` and `agents/` anchor with
  it.

### Theme

The `theme` key sets the default TUI theme. Valid values are the built-in themes:

```toml
theme = "catppuccin-frappe"
```

Valid values:

- `catppuccin-mocha` (default)
- `catppuccin-latte`
- `catppuccin-frappe`
- `catppuccin-macchiato`
- `nord`
- `gruvbox-dark`
- `gruvbox-light`
- `solarized-dark`
- `solarized-light`
- `tokyo-night`
- `tokyo-night-storm`
- `tokyo-night-day`
- `dracula`
- `one-dark`
- `one-light`

An unknown `theme` value is ignored with a log warning, and the next level in the order below applies. The theme can also be set per-launch with the `--theme` CLI flag, which overrides the config value; an unknown `--theme` value is an error. Selecting a theme in the TUI picker persists the choice to `$XDG_DATA_HOME/nu-agent/theme.json` (mode 0600), which is used on the next launch unless overridden by config or the CLI flag.

Resolution order (highest first):

1. `--theme` CLI flag
2. `theme` in config.toml
3. Saved preference file (written by the TUI picker)
4. Default: `catppuccin-mocha`

### Clipboard

The `clipboard_mode` key sets the backend a transcript copy writes through. Two
gestures copy: the keyboard `y` yank in visual mode, and the mouse selection's
copy when the left button comes up. Both write through the same backend; see
[Mouse and clipboard](@/docs/user/usage.md#mouse-and-clipboard) and [Keyboard
modes](@/docs/user/usage.md#keyboard-modes).

```toml
clipboard_mode = "auto"
```

Valid values:

- `auto` (default) — the environment selects the backend: OSC 52 when the
  session is remote or runs inside tmux or screen, the OS pasteboard otherwise
- `native` — the OS pasteboard, even over SSH or inside a multiplexer
- `osc52` — OSC 52 through the terminal, even on a local session

`auto` detects a remote session from three markers: a non-empty
`SSH_CONNECTION`, `SSH_TTY`, or `VSCODE_IPC_HOOK_CLI` selects OSC 52. A
multiplexer selects OSC 52 too, framed for that multiplexer: a non-empty `TMUX`
asks for a `tmux;` passthrough, and a non-empty `STY` for a bare DCS.

The copy can also be set per-launch with the `--clipboard` CLI flag, which
overrides the config value; an unknown `--clipboard` value is an error.

Resolution order (highest first):

1. `--clipboard` CLI flag
2. `clipboard_mode` in config.toml
3. Default: `auto`

An unknown `clipboard_mode` value is ignored with a log warning, and the
default `auto` applies.

### Highlight languages

The `highlight_languages` key sets the languages the transcript renderer
highlights. Code fences, edit diffs, and code cards render token channels for a
language on the list. A language outside the list renders plain tokens.

```toml
# Absent or empty: the built-in default list.
highlight_languages = []

# Every syntax syntect carries.
highlight_languages = ["all"]

# Exactly these languages.
highlight_languages = ["rust", "python", "nix"]
```

The built-in default list:

```text
rust, python, go, js, ts, json, yaml, toml, bash, sql, c, cpp, ruby, diff, nu, nix
```

An entry is a language name or a file extension. An entry the syntax set cannot
resolve is logged and skipped.

`syntect` 5.3 carries no TypeScript or TOML syntax, so `ts` and `toml` render
plain tokens even under `"all"`. Markdown is in the syntax set but is not on the
default list: an edit diff of a `.md` file renders plain tokens until you add
`markdown` to the list.

### Model roles

The `[models.<role>]` map defines named model roles. Each role is a set of per-role overrides for model selection and generation parameters. At minimum a `default` role must be present.

```toml
[models.default]
model = "openai/gpt-4o"
temperature = 0.3
max_tokens = 8192
max_context_tokens = 128000
max_tool_turns = 20
max_tool_result_bytes = 20000
max_image_bytes = 1000000
max_image_edge_px = 1568
max_image_pixels = 1150000
max_retries = 3
retry_base_delay_ms = 1000

[models.heavy]
model = "openai/gpt-4o"
temperature = 0.7
max_tokens = 16384
max_context_tokens = 200000
```

#### ModelRoleConfig field reference

| Field | Type | Description | Default |
|-------|------|-------------|---------|
| `model` | String (required) | Provider/model identifier (e.g. `"openai/gpt-4o"`), optionally with a `#<word>` reasoning suffix (see [Reasoning effort](#reasoning-effort)) | — |
| `temperature` | float | Response randomness, 0.0–2.0 | env / model block, else the provider default |
| `max_tokens` | int | Maximum tokens to generate | env, else the provider default |
| `max_context_tokens` | int | Context window size in tokens; drives compaction threshold | from `models.json` / 128,000 |
| `max_output_tokens` | int | Maximum output tokens | env / model block / `models.json`, else the provider default |
| `max_tool_turns` | int | Maximum tool execution turns per conversation turn | 20 in the pipeline modes, 256 in the TUI |
| `max_tool_result_bytes` | int | Truncation limit for the text face of a tool result in bytes; 0 = unlimited. An image block counts 0 here: the `max_image_*` keys are the bound on an image | 20,000 |
| `max_image_bytes` | int | Byte cap for an encoded image block; 0 = unlimited | 1,000,000 |
| `max_image_edge_px` | int | Largest edge of an image in pixels; a longer edge is downscaled; 0 = unlimited | 1568 |
| `max_image_pixels` | int | Largest pixel area of an image; an image over it is downscaled; 0 = unlimited | 1,150,000 |
| `max_tool_calls_per_subturn` | int | Maximum tool calls in a single LLM response; 0 = unlimited | 25 |
| `model_context_tokens` | int | Approximate context window for in-session token warnings | from `models.json` / none |
| `context_warning_threshold` | float | Fraction of `model_context_tokens` at which to warn, above 0.0 and up to 1.0 | 0.6 |
| `additional_params` | table | Provider-specific parameters forwarded verbatim to the completion request body (see [Additional Parameters](#additional-parameters)) | none |
| `read_timeout_secs` | int | HTTP read timeout in seconds; 0 = disable | 120 |
| `max_retries` | int | Retry attempts for transient errors | 3 |
| `retry_base_delay_ms` | int | Base backoff in ms, doubles each attempt, capped at 30s | 1,000 |
| `output_budget_empty_remedy` | string | Custom empty-output OutputBudget remedy text shown to the model on feedback retry | built-in default |
| `output_budget_remedy_mode` | string | OutputBudget remedy mode: `empty_output` or `shorter_response` | `empty_output` |
| `output_budget_raise_enabled` | bool | Opt-in auto-raise of max_tokens on OutputBudget feedback retries | `false` |
| `output_budget_raise_multiplier` | float | Multiplier applied to the effective max_tokens for a raised retry | `2.0` |
| `output_budget_raise_cap` | int | Absolute ceiling for the raised max_tokens | `32768` |
| `repetition_guard` | bool | Enable/disable repetition guard (tool-call + output repetition detection) | `true` |

All fields except `model` are optional. When omitted, the value is inherited from the next level in the [resolution priority](#resolution-priority).

### Reasoning effort

A model spec may name a reasoning effort level as a suffix: `provider/model#<word>`. The first `#` starts the level, and the grammar is the same on every surface.

```toml
[models.heavy]
model = "anthropic/claude-sonnet-4-6#high"
```

```yaml
---
model: openai/gpt-5.4#low
---
```

```sh
agent --model "copilot/gemini-4-hydrogen#high" "summarise this"
```

In the TUI model picker (`/models`, or Ctrl-P → `Models`), confirming a model whose cache row lists levels opens a second popup: `Default` first, then the model's listed levels. `Default` switches to `provider/model` with no suffix; a level switches to `provider/model#<word>`. `Esc` returns to the model list. A model with no listed levels switches straight away.

`none` is not an effort level. It is the off-setting, and `provider/model#none` turns reasoning off — the picker offers it wherever the model's row lists it. Every other word selects an effort level. Internally the two are different values: `none` is carried as reasoning-off, the other words as an effort level.

| Level word | OpenAI Chat / Responses | Anthropic | Gemini native | Ollama | Copilot /chat | Default when omitted |
| --- | --- | --- | --- | --- | --- | --- |
| minimal | accepted, validated per row | not in any Claude row | accepted on flash-lite rows | rejected | typed rejected; raw `reasoning_effort` only | never a default |
| low | accepted (row-validated) | accepted | accepted | accepted (`think:"low"`) | raw only | — |
| medium | accepted; API default | accepted; default for Claude Opus 5.5 and Haiku 5.5 | accepted; default for gemini-4-carbon, gemini-4-argon, gemini-3.8-flash, gemini-3.6-flash | accepted (`think:"medium"`) | raw only | — |
| high | accepted | accepted; default for most Claude models | accepted; default for gemini-4-hydrogen and gemini-4-neon | accepted (`think:"high"`) | raw only | — |
| xhigh | accepted on 5.4+ and gemini-4/grok-4.6+ rows | accepted on Claude 4.7+ rows | accepted; rejected on the gRPC route | rejected | raw only | — |
| max | accepted on 5.6+/6+ rows; rejected on Azure Chat | accepted on 5.x and Claude 4.6+ rows | rejected unless the row lists it | accepted (`think:"max"`) | raw only | — |
| none (off, not a level) | `reasoning_effort:"none"`, rejected where the row or model cannot disable reasoning | `thinking:{type:"disabled"/"between_tools"}` | `thinkingLevel:"minimal"` (levels models) or `thinkingBudget:0` (budget models) | `think:false` | raw `reasoning_effort:"none"` only (same unverified relay) | — |
| (nothing sent) | | | | | | `medium` (OpenAI), per model (Gemini), `high` or `medium` (Anthropic), undocumented (Ollama), backing model's (Copilot, presumed) |

The words and their encodings are rig's. A model's listed levels come from the models cache: after `agent models sync`, a model shows the levels its row lists, and a switch refuses a word the row does not list. A model the cache does not list is decided by rig's builtin catalog row for the same `provider/model`: the switch applies that row's rule, so a listed level passes and an unlisted one is refused with the levels the row lists. A model **neither** the models cache **nor** rig's catalog describes refuses the suffix at resolve, naming the reason — no suffix on such a model resolves as before, so **drop the suffix for local-server models** the catalogs do not cover. `none` is accepted only where the row can switch reasoning off: a model that cannot rejects the off-setting.

On the copilot Chat route rig refuses the typed option, so nu-agent sends `reasoning_effort` under the provider passthrough parameters instead; the key reaches the request body unmodified, and reasoning-off sends the same key with `"none"`. The relay is observed behaviour, not a published API contract — treat it as an unverified pass-through until a live request confirms it. A copilot model whose id contains `codex` routes to the OpenAI Responses wire, where rig's typed option applies.

### Providers

```toml
[providers.openai]
api_key = "store:openai"       # vault lookup, env: reference, or omit for the default vault lookup
base_url = "https://api.openai.com/v1"   # optional override
provider = "openai"            # provider implementation (default: the key itself)
name = "OpenAI"                # optional display name
preamble = "You are helpful." # optional provider preamble
catalog = "openai"             # models.dev cache section (default: the block name)

[providers.openai.models.gpt-4o]
# per-model overrides (temperature, limits, pricing, name, tool_call, preamble)
```

#### ProviderConfig field reference

| Field | Type | Description |
|-------|------|-------------|
| `api_key` | String | A `store:`, `env:`, or `cmd:` reference (see [Secret Storage](#2-secret-storage)). Omit the field for the default vault lookup. A raw key literal is rejected at startup. |
| `base_url` | String | Custom API endpoint URL |
| `provider` | String | Provider implementation to use (e.g. `"openai"` for a `github-copilot` provider or any OpenAI-compatible endpoint) |
| `name` | String | Provider display name |
| `preamble` | String | Optional system preamble |
| `catalog` | String | The models.dev cache section this block's endpoint serves. Defaults to the block name. See [The models cache](#the-models-cache). |
| `models` | table | Per-model configuration keyed by model id |

#### The models cache

The local models cache (`agent models sync`) files each provider's models under
its models.dev key. That key often differs from the name you give the block:
models.dev files a local Ollama under `ollama-cloud`, and GitHub Copilot under
`github-copilot`.

`catalog` is how a block reaches its section. There is no name mapping: a block
named `ollama` reaches no section unless it declares one.

```toml
[providers.ollama]
provider = "ollama"
catalog = "ollama-cloud"   # the block now serves the ollama-cloud section
```

A block that declares a section owns it: the model picker lists every row in
that section, and the pricing ladder and the limits fill read the block's rows.
A block with no declared section serves only the models it declares, and joins
no cache metadata or price for them.

`agent models list --provider <name>` filters the cache by its own keys, not by
config block names, so `agent models list --provider ollama` lists nothing —
the cache has no `ollama` section. Use `--provider ollama-cloud`.

> **Note:** The `[providers.<name>]` block is **optional**. If omitted, the model is resolved from `models.default.model` with environment variables as the fallback for API keys and base URLs. Providers that don't require authentication (like Ollama) can be used with just `models.default.model = "ollama-cloud/glm-5.2"` and no provider block at all.

#### Model format

All models use `provider/model` format:

- `ollama/gemma4:31b`
- `openai/gpt-4o`
- `anthropic/claude-sonnet-4-6`
- `github-copilot/claude-sonnet-4.6`

#### Per-model pricing

A model no shipped catalog prices — a local Ollama classic, a private
gateway model — stays tokens-only unless you price it yourself. Set
`pricing` on the model's block:

```toml
[providers.ollama.models."llama3.3".pricing]
input = 0.0        # required, USD per million input tokens
output = 0.0       # required, USD per million output tokens
cache_read = 0.0   # optional, USD per million cached input tokens
cache_write = 0.0  # optional, USD per million cache-write tokens
```

Quote a model id that contains a dot: TOML reads an unquoted
`models.llama3.3` as the nested keys `llama3` → `3`.

| Field | Type | Description |
|-------|------|-------------|
| `input` | Float | Required. USD per million uncached input tokens. |
| `output` | Float | Required. USD per million output tokens, reasoning included. |
| `cache_read` | Float | Optional. USD per million input tokens read from the cache. Omit it and a call that reads the cache reports a lower-bound cost. |
| `cache_write` | Float | Optional. USD per million input tokens written to the cache. Omit it and a call that writes the cache reports a lower-bound cost. |

This is the pricing ladder's config outcome, and it **wins**: a configured
price re-prices the model even when its models.dev row lists a cost. The
shipped row is the fallback. See [Model pricing](@/docs/user/usage.md#model-pricing) for
the full ladder.

### OpenAI-compatible providers

Any provider that implements the OpenAI Chat Completions API (`POST /chat/completions`) works with `provider = "openai"` and a custom `base_url`.

```toml
[models.default]
model = "together/meta-llama/Meta-Llama-3.1-70B-Instruct-Turbo"

[providers.together]
provider = "openai"
api_key = "store:together"
base_url = "https://api.together.xyz/v1"

[providers.together.models."meta-llama/Meta-Llama-3.1-70B-Instruct-Turbo"]
```

This works for Together AI, Groq, OpenRouter, vLLM, LiteLLM, and any other OpenAI-compatible endpoint.

### Session store

```toml
[session_store]
store_type = "sqlite"    # "sqlite" (default) or "memory"
```

- `store_type` — `"sqlite"` (default) or `"memory"`

One backend writes the store: SQLite. It holds every session in
`{cache}/{APP_DIR_NAME}/sessions.db`, or in an in-memory database when
`"memory"` is selected — nothing persists after the process exits there, which
suits a run you throw away. The file has no key of its own:
the cache ladder in [Paths](#paths) moves it, and nothing else does.

Precedence for store type: CLI `--store` flag > `AGENT_SESSION_STORE_TYPE` env var > config > built-in default (SQLite).

### Compaction

```toml
[compaction]
enabled = true                   # compact on its own near the window, and after a request the provider refused as too long
reserve_tokens = 16384           # tokens of the model's input limit kept free for the reply
keep_recent_tokens = 20000       # about how many tokens of the newest messages stay as they are
```

Every key is optional: a key left out keeps the built-in default. The block accepts exactly
these three keys, and a key it does not define fails the load as unknown.

Compaction triggers when the tokens the next request would send exceed the model's input
limit less `reserve_tokens`. The estimate counts the conversation's messages, the session
preamble, and the tool definitions the request carries. A model whose input limit is unknown
never trips it. A request the provider refuses as too long compacts without waiting for the
threshold, and the turn recovers in that same turn: the summary lands and the request goes
out again over the compacted context.

- `enabled` (bool) — whether a conversation is compacted on its own: near the window, and
after a request refused as too long. `/compact` works either way. Unset = `true`.
- `reserve_tokens` (u64) — tokens of the model's input limit kept free below the trigger: the
request fires compaction when it would leave less than this free. Unset = `16384`.
- `keep_recent_tokens` (u64) — about how many tokens of the newest messages stay as they are;
the older ones become the summary. Unset = `20000`.

A `/compact` focus (`/compact` args) stays reserved: it has no config key and keeps the
built-in default.

`max_context_tokens` lives on the active model role, not in the `[compaction]` block, but it
is the window `reserve_tokens` is measured against. Set it to match your model's actual
context window.

The summarizer is the active model: every compaction call — the threshold schedule and
the one `/compact` asks for — runs on the model the turn sends to, and follows a mid-session
model switch. The call is priced at that model's rates. A transient stream failure retries
the summarizer call once before the compaction fails.

The summary request includes the session's preamble as a labeled section, keeps your own
text whole, keeps the beginning and the end of an over-long tool result, and lists the files
the session read and edited. The summary records what became of the work — whether changes
are uncommitted, committed, or pushed — carries only the questions that are still open,
lets newer messages outrank the previous summary, and never mentions the compaction.

### Agents

```toml
[agents]
planner_enabled = true
maker_enabled = true
default = "planner"       # default persona at startup
fallback = "coder"       # optional .agents/<name>.md persona when default built-in is disabled
```

Defaults: planner enabled, maker enabled, `default` = `"planner"`, no fallback. `fallback` is used only when `default` names a disabled built-in persona and must reference a file under `.agents/` or `$XDG_CONFIG_HOME/nu-agent/agents/`.

### A2A

```toml
a2a_enabled = true
```

The key is read from this file and reported to plugins as `a2a-enabled` by
[`agent-config`](@/docs/user/plugins.md#agent-config). Its default is `false`.
It enables nothing by itself: the A2A server and the incoming-task bridge
follow the session mode, and `agent a2a` marks its session a2a-capable whether
or not the key is set. Other entry points start no A2A server.

### Plugins

A plugin is a directory that holds the plugin's own entry script at its root:
`mod.nu` in a build with the Nushell backend, `init.lua` in a build with the Lua
backend. That script declares tools, a prompt supplement, and lifecycle
notifications, and the host installs each declared part when the session starts.
Discovery needs no entry: the plugin directory is scanned recursively, every
directory at any depth holding the entry script of the build is one plugin — and
the scan does not descend into one — and the plugin's manifest declares its own
name.

```toml
[plugins]
path = "plugins"
exec_timeout = 10000
```

Fields:

- `path` — the directory holding one subdirectory per plugin. A relative path
  resolves against the directory that holds `config.toml`; an absolute path is used
  as written. Omit it to use the config directory's own `plugins` subdirectory.
- `exec_timeout` — wall-clock bound one plugin lifecycle handler may take, in
  milliseconds. Omit it to use the built-in default `10000`.

An unknown key in the table, or an entry array in place of the table, rejects the
whole `config.toml`: the table is parsed with `deny_unknown_fields`, so a
misspelled key never sits there overriding nothing.

The plugin directory resolves in this order, highest first:

1. `--plugin-path <dir>`
2. `AGENT_PLUGIN_PATH`
3. `path` in the `[plugins]` table
4. the config directory's own `plugins` subdirectory

Discovery is fail-open. A subdirectory without the entry script is not a plugin
and is skipped silently, an absent plugin directory holds no plugins, and a plugin
whose script does not load is logged and skipped while the remaining plugins load.

A plugin that declares `on_prompt` composes a turn-scoped section of the turn's
user message under the [`on_prompt` budget](#on-prompt-budget). See
[Plugins](@/docs/user/plugins.md) for the script shape, the handler commands,
and the host commands.

#### Plugin handler deadline

`exec_timeout` bounds one lifecycle handler's evaluation, in milliseconds. It is
the wall-clock ceiling an observe-only handler may take before the harness stops
waiting and logs the deadline.

```toml
[plugins]
exec_timeout = 10000
```

Unset, it is `10000` (ten seconds). A handler that runs past it is logged and the
next one runs; the turn and the session continue. The file is the only input: no
CLI flag and no environment variable override it.

## Permissions

The `[permissions]` table controls tool execution policy.

```toml
[permissions]
"*" = "ask"           # global default
read = "allow"
glob = "allow"
grep = "allow"
edit = "ask"
http = "ask"
skill = "ask"
decision_timeout_secs = 60   # auto-deny an unanswered card after 60s; 0 waits forever
```

### Actions

- `"allow"` — execute without prompting
- `"deny"` — block execution silently
- `"ask"` — prompt the user for approval (TUI mode); deny in non-interactive mode

### Global policy

`"*"` sets the default action for any tool not explicitly listed. Defaults to `"ask"` (TUI) or `"deny"` (pipeline) if omitted.

### Decision timeout

`decision_timeout_secs` sets how long an interactive permission card waits for a decision before it auto-denies. The default is `60`. `0` waits forever.

A timeout is a denial, not a turn failure: the tool is skipped, the turn continues, and an A2A caller receives a completed task whose answer explains the denial. The timeout applies to every card, including cards from user-submitted turns. Raise the value to read longer, or set `0` to restore wait-forever behavior.

### Nested field rules

```toml
[permissions.nu.command]
"rm*" = "deny"
"git push*" = "deny"
"*" = "ask"
```

### Precedence

1. Base config (`[permissions]` in `config.toml`)
2. Agent persona overlay (from persona front matter)
3. CLI `--permissions` flag (highest priority)

### Safe defaults

When no `[permissions]` section exists: `read`, `glob`, `grep` → `allow`; `c5t_get*`, `c5t_list*` → `allow`; `ast` → `allow`; `nu` → `ask`; everything else → `ask` (TUI) or `deny` (pipeline).

## Tree-sitter tools (code analysis)

The tree-sitter tools perform structural code analysis using tree-sitter grammars. They are language-generic — they work with any tree-sitter grammar you have installed. They are read-only and auto-allowed by default.

### Prerequisites

Install the tree-sitter CLI via your package manager:

```sh
# macOS (Homebrew)
brew install tree-sitter

# Debian/Ubuntu
apt install tree-sitter

# Arch
pacman -S tree-sitter

# Windows (scoop)
scoop install tree-sitter
```

### Setup steps

1. **Create the config file** (once):

   ```sh
   tree-sitter init-config
   ```

   This creates `config.json` at the platform config location (see below).

2. **Clone grammar repos** into a directory you will list in `parser-directories`:

   ```sh
   git clone https://github.com/tree-sitter/tree-sitter-rust ~/code/tree-sitter-rust
   git clone https://github.com/tree-sitter/tree-sitter-python ~/code/tree-sitter-python
   ```

3. **Add the directory to the config** — edit `config.json` and add:

   ```json
   {
     "parser-directories": ["/Users/yourname/code"]
   }
   ```

4. **Build each grammar**:

   ```sh
   cd ~/code/tree-sitter-rust
   tree-sitter build
   ```

   This creates `build/rust.so` (or `.dylib` on macOS, `.dll` on Windows).

### Config file location

The config file is resolved in this order:

| OS | Path |
|----|------|
| Any | `$TREE_SITTER_DIR/config.json` (env var override) |
| Linux | `$XDG_CONFIG_HOME/tree-sitter/config.json` or `~/.config/tree-sitter/config.json` |
| macOS | `~/Library/Application Support/tree-sitter/config.json` |
| Windows | `%APPDATA%/tree-sitter/config.json` |

### Config format

The config is a JSON file with a `parser-directories` array:

```json
{
  "parser-directories": ["/Users/yourname/code"]
}
```

Any subdirectory of a listed directory whose name starts with `tree-sitter-` is recognized as a grammar repo. The language name is the suffix — `tree-sitter-rust` → language `rust`, `tree-sitter-python` → `python`.

### Grammar discovery

The tools build a grammar cache on first use:

1. Reads `parser-directories` from the config file.
2. Scans each directory for `tree-sitter-*` subdirectories.
3. For each grammar, looks for a compiled shared library in this order:
   1. `<grammar_dir>/build/<language>.<ext>` — if built in the `build/` subdir
   2. `<grammar_dir>/<language>.<ext>` — grammar dir root (default `tree-sitter build` output)
   3. `<cache_dir>/lib/<language>.<ext>` — XDG cache `lib/` subdirectory
4. Loads the symbol `tree_sitter_<language>` from the shared library.

The cache is built once per process. If you install a new grammar, restart the agent.

### Cache path

Compiled grammars are read from the grammar cache at `{cache base}/tree-sitter/lib/`:

| Platform | Path |
|----------|------|
| All platforms | `{cache base}/tree-sitter/lib/` — `$XDG_CACHE_HOME/tree-sitter/lib/` or `~/.cache/tree-sitter/lib/` by default |

The cache base follows the cache ladder: `NU_AGENT_CACHE_HOME` > `[paths].cache_home` > `XDG_CACHE_HOME` > `~/.cache` under `$HOME`. See [Paths](#paths) for the ladder rules.

The `tree-sitter/` directory keeps no app-dir segment and no `-dev` split: the grammar cache is deliberately shared with the `tree-sitter` CLI, which writes the same layout.

### Supported languages

ANY language with a tree-sitter grammar. The tools are language-generic — Rust, Go, Python, TypeScript, Nix, TOML, JSON, YAML, and more. Search for grammars at <https://github.com/tree-sitter> or clone the grammar repo and run `tree-sitter build`.

### Tool

One tool, `ast`. The `mode` field selects the walk; each mode reads its own
required fields beside `path` and `language`.

**`mode: "query"`** — run an S-expression tree-sitter query against source code.

- Required: `path`, `language`, `query`
- Optional: `captures` (array of strings), `max_matches` (int, default 100), `include_text` (bool, default true)

```json
{"mode": "query", "path": "src/main.rs", "language": "rust", "query": "(function_item name: (identifier) @name)"}
{"mode": "query", "path": "src/main.rs", "language": "rust", "query": "(struct_item name: (type_identifier) @name)", "captures": ["name"], "include_text": false}
```

**`mode: "nodes"`** — list AST nodes of a given type in source code.

- Required: `path`, `language`, `node_type`
- Optional: `max_matches` (int, default 200), `include_text` (bool, default false)

```json
{"mode": "nodes", "path": "src/main.rs", "language": "rust", "node_type": "match_arm"}
{"mode": "nodes", "path": "src/main.rs", "language": "rust", "node_type": "function_item", "include_text": true}
```

**`mode: "refs"`** — find every identifier occurrence of a name by text equality, limited to the grammar's `identifier` and `type_identifier` nodes; the declaration's own name counts as an occurrence.

- Required: `path`, `language`, `name`
- Optional: `max_matches` (int, default 100)

```json
{"mode": "refs", "path": "src/main.rs", "language": "rust", "name": "Config"}
{"mode": "refs", "path": "src/lib.rs", "language": "rust", "name": "parse", "max_matches": 50}
```

**`mode: "tree"`** — dump the full S-expression parse tree of source code.

- Required: `path`, `language`
- Optional: `max_depth` (int, default unlimited)

```json
{"mode": "tree", "path": "src/main.rs", "language": "rust", "max_depth": 3}
{"mode": "tree", "path": "main.py", "language": "python", "max_depth": 5}
```

**`mode: "outline"`** — list a file's definitions as a hierarchy with positions.

- Required: `path`, `language`
- Each entry carries `kind`, `name`, the node position, and the `children` nested inside it
- A file without definitions returns an empty list

```json
{"mode": "outline", "path": "src/main.rs", "language": "rust"}
```

**`mode: "definitions"`** — list a file's definitions flat, each with its declaration header.

- Required: `path`, `language`
- Each entry carries `kind`, `name`, `header` (the declaration text up to the body, on one line), and the node position
- A file without definitions returns an empty list

```json
{"mode": "definitions", "path": "src/main.rs", "language": "rust"}
{"mode": "definitions", "path": "main.go", "language": "go"}
```

A definition is a node that declares a name and opens a body: a function, a type
with a body, a module, a class, a method. Both modes read the grammar's own field
metadata, so any installed grammar works; a container that declares no name (a
Rust `impl` block) is not itself a definition, and the members it encloses are
listed under the nearest named ancestor. An expression that carries the same two
fields declares nothing and is not listed: a Rust struct literal names a type and
opens a body without defining anything. A grammar whose declarations carry no
`name` field is not supported: Kotlin names a definition through a positional
identifier, so neither mode lists a Kotlin definition.

Other languages:

```json
{"mode": "query", "path": "main.py", "language": "python", "query": "(function_definition name: (identifier) @name)"}
{"mode": "nodes", "path": "main.go", "language": "go", "node_type": "function_declaration"}
{"mode": "refs", "path": "default.nix", "language": "nix", "name": "buildInputs"}
```

### Error messages

| Message | Cause | Fix |
|---------|-------|-----|
| `No tree-sitter config found. Run tree-sitter init-config to create one.` | No config file exists at any platform location. | Run `tree-sitter init-config`. |
| `Failed to load tree-sitter config: ...` | Config file exists but is unreadable (permissions, corrupt). | Check file permissions; delete and re-run `tree-sitter init-config`. |
| `Failed to parse tree-sitter config: ...` | Config JSON is invalid or missing `parser-directories`. | Open the config and fix the JSON; ensure `parser-directories` is an array. |
| `No tree-sitter grammar found for language 'rust'. File: '...'. Install the rust grammar: clone the tree-sitter-rust repo and run tree-sitter build in it.` | No grammar dir for the requested language was found in any `parser-directories`. | Clone the `tree-sitter-rust` repo and run `tree-sitter build` in it. |
| `Grammar for rust found at ... but not compiled. Run tree-sitter build in the grammar directory.` | Grammar repo exists but has no compiled shared library in `build/`, the grammar root, or the cache `lib/` subdir. | `cd <grammar-dir> && tree-sitter build`. |
| `Failed to load grammar for rust: ...` | Shared library found but could not be loaded (wrong architecture, missing deps). | Rebuild: `tree-sitter build` in the grammar dir. |
| `Failed to load grammar for rust: symbol 'tree_sitter_rust' not found: ...` | Shared library loaded but does not export the expected symbol. | Delete and re-clone the grammar repo, then rebuild. |
| `Cannot read <path>: ...` | The `path` argument could not be read: it does not exist, it is a directory, permission was denied, or the file is not valid UTF-8. | Give `path` a single text file the process can read; use `glob` to find files, not a directory path. |
| `Invalid tree-sitter query: ...` | The `query` S-expression is malformed or uses an unknown node name. | Check node names with `mode: "tree"`; fix the query. |
| `Invalid ast arguments for mode '<mode>': ...` | Argument JSON does not match the named mode's schema: a required field is missing or mistyped. | Check the mode's required fields (`query` for query, `node_type` for nodes, `name` for refs) and their types. |
| `Invalid ast arguments: ...` | Argument JSON does not name a known `mode`: the field is missing, mistyped, or holds an unknown value. | Set `mode` to `query`, `nodes`, `refs`, `tree`, `outline`, or `definitions`. |

### Permission

The `ast` tool is read-only and auto-allowed in `safe_defaults`. It does not modify files.

## MCP Servers

The `[mcp]` table configures MCP servers. Each server is a sub-table keyed by name.

```toml
[mcp.context7]
transport = "http"
url = "https://mcp.context7.com/mcp"

[mcp.c5t]
transport = "sse"
url = "http://0.0.0.0:3737/mcp"
enabled = true

[mcp.nu]
transport = "stdio"
command = "nu-mcp"
args = ["--add-path", "/tmp"]
enabled = false

[mcp.nu.env]
GIT_PAGER = ""
```

### Transports

- `"stdio"` — spawns a local process, requires `command`
- `"sse"` — Server-Sent Events, requires `url`
- `"http"` — HTTP streaming, requires `url`

### Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `transport` | String | **yes** | `stdio`, `sse`, or `http` |
| `url` | String | for `sse`/`http` | Server URL |
| `command` | String | for `stdio` | Command to launch |
| `args` | Array | no | Command arguments |
| `cwd` | String | no | Working directory for stdio |
| `env` | Table | no | Extra environment variables |
| `headers` | Table | no | Extra HTTP headers (sse/http) |
| `enabled` | Bool | no | Default `true` |

### Auth (optional)

```toml
[mcp.api]
transport = "http"
url = "https://api.example.com/mcp"

[mcp.api.auth]
type = "bearer"
token = "your-token"
```

Auth types: `none` (default), `bearer` (requires `token`), `oauth` (requires http/sse transport; supports `client-id`, `client-secret`, `scope`, `redirect-uri`).

### Auth commands

- `agent mcp auth login <server>` — start OAuth flow
- `agent mcp auth logout <server>` — clear credentials
- `agent mcp auth status` — show auth status for all servers

## 2. Secret Storage

The Vault stores all secrets. The Vault is the only interface to secret storage. No other component reads a secret directly.

### Startup hierarchy

The Vault probes backends at startup. The first available backend wins. No config section is necessary.

1. **OS keychain** — macOS Keychain, Linux Secret Service, or Windows Credential Manager.
2. **File store** — a JSON file in `$XDG_DATA_HOME/nu-agent/` with `0600` permissions. The agent uses this backend when no keychain is available.
3. **Environment only** — no stored secrets. Lookups return nothing. The agent uses environment variables and `.env` files only.

The Vault always selects a backend. The agent never fails because a keychain is absent.

| Backend | Storage | Use case |
|---------|---------|----------|
| Keychain | OS credential store | Desktop systems with a keychain |
| File | JSON file, mode `0600` | Headless Linux, containers with a mounted data directory |
| Environment only | Nothing | Containers and machines without a keychain |

### `AGENT_VAULT_BACKEND` override

Set `AGENT_VAULT_BACKEND` to select the backend explicitly. The override replaces the startup hierarchy.

| Value | Backend |
|-------|---------|
| `env` | Environment only. The agent probes nothing. |
| `file` | File store. The agent falls back to environment only when the file store is unavailable. |
| `keychain` | OS keychain. The agent falls back to the file store, then to environment only, when no keychain is present. A keychain that is present but cannot be opened stops startup with an error that names `AGENT_VAULT_BACKEND=file` as the escape. |
| `auto` | The startup hierarchy. This is the default. |

An unknown value logs a warning and uses the startup hierarchy.

Set `AGENT_VAULT_BACKEND=env` for a container or a machine without a keychain.

### `.env` files

The agent loads two `.env` files at startup, before it reads any environment variable:

1. `$XDG_CONFIG_HOME/nu-agent/.env` — user-level, always loaded.
2. `./.env` — project-level, loaded when the file exists.

The loader sets a variable only when the process environment does not already contain it. The loader skips malformed lines and continues.

The order of the two files gives the user-level file priority. The loader reads the user-level file first. Because the loader never overwrites a variable, a key in both files takes the user-level value.

Supported line forms:

```sh
# A comment line is skipped
OPENAI_API_KEY=sk-from-file
export ANTHROPIC_API_KEY=sk-ant
QUOTED="value with spaces"
SINGLE='single quoted'
```

The agent does not support multiline values, escape sequences, or variable interpolation.

### `store:` reference syntax

Reference a stored credential from `config.toml` with a `store:` prefix:

```toml
[providers.openai]
api_key = "store:openai"
```

At runtime, the Vault resolves `store:openai` to the credential for `openai`. The credential is an API key or an OAuth access token. The syntax is identical for every backend.

### `env:` reference syntax

Reference an environment variable from `config.toml` with an `env:` prefix:

```toml
[providers.my-gateway]
api_key = "env:MY_GATEWAY_KEY"
```

At runtime, the resolver reads `MY_GATEWAY_KEY` from the environment. Use `env:` for a non-standard variable name. The automatic `{PROVIDER}_API_KEY` reading (for example `OPENAI_API_KEY`) needs no `env:` reference. When the named variable is absent, the resolver sets `api_key` to None and logs a warning. The resolver never uses the `env:VAR_NAME` string as a key.

### `cmd:` reference syntax

Run a command and use its stdout as the value. The `cmd:` prefix works in any string value in `config.toml`, not only `api_key`:

```toml
[providers.openai]
api_key = "cmd:op read 'OpenAI API Key'"

[mcp.gh.env]
GITHUB_TOKEN = "cmd:gh auth token"
```

The loader splits the text after `cmd:` with POSIX word-splitting rules, so a quoted argument keeps its spaces. It runs the command once at load time and substitutes the trimmed stdout. A resolved value is never resolved again, so an output that starts with `cmd:` stays literal.

The command must exit with status 0 and write a non-empty stdout. Any other result is a hard error at startup. The agent refuses to start and reports the key path, the command, the exit code or I/O error, and stderr. The error never contains the command's stdout.

The default timeout is 30 seconds. Set `AGENT_CMD_TIMEOUT_SECS` in the environment, or `cmd_timeout_secs` in `config.toml`, to change it. The environment variable wins.

The loader runs the command directly, without a shell. It does not interpret Windows shell syntax.

### Default vault lookup

Omit the `api_key` field to look up the credential by provider element name:

```toml
[providers.openai]
# no api_key field — the agent looks up provider:openai in the Vault
```

The resolver looks up `provider:<name>` in the Vault, where `<name>` is the `providers.<name>` element name. When the Vault holds no entry, the resolver leaves `api_key` as None.

### Raw key literals are rejected

A raw key literal in `config.toml` is a hard error at startup:

```toml
[providers.openai]
api_key = "sk-raw-literal"   # REJECTED: not a store:, env:, or cmd: reference
```

The agent refuses to start and reports: `api_key in [providers.openai] must be a store:, env:, or cmd: reference, not a raw value. Use: agent provider auth login openai`. Every `providers.<name>.api_key` value must start with `store:`, `env:`, or `cmd:`, or the field must be omitted.

### Precedence

Highest priority first:

| Priority | Source | Notes |
|----------|--------|-------|
| 1 | CLI flags | `--api-key` overrides all other sources |
| 2 | Environment variables | Set in the shell, or read from a `.env` file. Includes `{PROVIDER}_API_KEY` and `env:` references |
| 3 | `config.toml` `api_key` | A `store:`, `env:`, or `cmd:` reference. A `cmd:` reference resolves at load |
| 4 | Vault | Resolves a `store:` reference, or the default `provider:<name>` lookup when `api_key` is omitted |
| 5 | Built-in defaults | Hardcoded fallbacks |

An environment variable always overrides a stored credential. For example, `OPENAI_API_KEY=sk-temp agent run` uses `sk-temp` even when the Vault holds a key for `openai`.

The agent reads the `api_key` from `config.toml` only when no environment variable supplies a key. The Vault does not override an environment variable, because the Vault resolves only the `store:` reference that `config.toml` supplies, or the default lookup when `api_key` is omitted.

### Managing credentials

Use the `agent provider auth` commands:

```sh
# Store an API key for a provider (interactive prompt, or via --api-key)
agent provider auth login openai
agent provider auth login openai --api-key sk-...

# GitHub Copilot uses the OAuth device-code flow
agent provider auth login github-copilot

# Clear stored credentials for a provider
agent provider auth logout openai

# Show stored credentials (provider, type, expiry)
agent provider auth status
```

`agent provider auth status` outputs one row per stored provider credential. Each row shows the credential type (`api_key` or `oauth`) and, for OAuth, the token expiry timestamp.

## 3. models.json

`nu-agent` can cache the `models.dev` database locally to power model discovery, context-window metadata, and the model picker. The cache lives at `$XDG_DATA_HOME/nu-agent/models.json`.

### Syncing

```sh
agent models sync
```

Fetches the latest specs from `models.dev` and writes them to the local cache. Prints a summary such as `Synced 120 providers, 3000 models`.

### Listing

```sh
agent models list                       # all models in the cache
agent models list --provider openai     # only openai models
```

The plugin command returns one record per model with `provider`, `model`, `name`, `context`, `output`, `tool_call`, `reasoning`, `input_cost`, and `output_cost`. `reasoning` lists the reasoning levels the model's row records, in catalog order (`none` included where the row lists it), and is null when the cache lists none. The cost fields hold the price in USD per million tokens, or null when the cache has no price for the model. The CLI table prints the same rows with `PROVIDER`, `MODEL`, `CONTEXT`, `OUTPUT`, `TOOLS`, and `COST` columns, the price in `COST` formatted as `$3.00/$15.00` (input/output) or `-` when no price is cached. If the cache does not exist, it instructs you to run `agent models sync` first.

When a models cache is present, the model picker and `resolve_model()` use its context/output limits to fill missing `max_context_tokens` / `max_output_tokens` values (see [resolution priority](#resolution-priority)).

When a provider block's name equals its cache section key (for example `ollama-cloud`), the model picker lists that section's full model set, with rows the block does not declare rendered unmarked.

## Resolution priority

When resolving the runtime config for a model, values are filled from the highest-priority source that sets them, falling through to the next. Highest to lowest:

1. **CLI flags** — `--model`, `--api-key`, `--base-url`, `--temperature`, `--max-context-tokens`, `--max-output-tokens`, `--max-turns`, `--on-prompt-budget-tokens`, and `--repetition-guard` override all config
2. **Persona front matter** — a persona's `model:` field selects a role or literal model
3. **Role-level config** — the `[models.<role>]` record for the selected role (e.g. `models.heavy`)
4. **Provider/model-level config** — `[providers.<name>]` and `[providers.<name>.models.<model>]`
5. **models.json cache** — fills `max_context_tokens`, `max_output_tokens`, and `model_context_tokens` when not already set by the levels above, and clamps a `max_output_tokens` above the cache's known output cap down to that cap
6. **Environment variables** — `AGENT_*` vars and `{PROVIDER}_API_KEY`. A provider or model block overrides an `AGENT_*` value. `{PROVIDER}_API_KEY` is the one inversion in this order: it outranks the `api_key` a provider or model block sets, and it outranks the Vault. Every other key follows the order above
7. **Vault** — resolves the `store:` reference `config.toml` supplies, or performs the `provider:<name>` lookup when `api_key` is omitted. It never overrides an environment variable
8. **Built-in defaults** — hardcoded fallbacks

Except for `api_key`, a value set at a higher priority is never overridden by a lower one. For example, if a role sets `temperature`, provider-level or env values for `temperature` are ignored.

### Persona `model:` resolution rules

1. `model: heavy` (no slash, matches a role in `[models]`) → resolves to that role's `ModelRoleConfig`
2. `model: provider/model` (contains a slash) → used as-is as a literal model identifier, with no role-level overrides; the provider block, the models cache, and the environment still apply. A `#<word>` suffix rides the literal and selects the model's reasoning effort (see [Reasoning effort](#reasoning-effort))
3. `model: foo` (no slash, not a role) → **error** at startup
4. No `model:` field → falls back to `models.default`
5. CLI `--model provider/model` → overrides everything

## Environment variable fallback

Environment variables still work as a fallback when `config.toml` and the Vault leave a value unset, with one inversion: a `{PROVIDER}_API_KEY` outranks the `api_key` a provider block sets.

- `AGENT_BASE_URL`
- `AGENT_TEMPERATURE`
- `AGENT_MAX_TOKENS`
- `AGENT_MAX_CONTEXT_TOKENS`
- `AGENT_MAX_OUTPUT_TOKENS`
- `AGENT_MAX_TOOL_TURNS`
- `AGENT_MAX_TOOL_RESULT_BYTES` — max bytes per tool call before truncation (default 20000; `0` = unlimited)
- `AGENT_MAX_IMAGE_BYTES` — byte cap for an encoded image block (default 1000000; `0` = unlimited)
- `AGENT_MAX_IMAGE_EDGE_PX` — largest edge of an image in pixels (default 1568; `0` = unlimited)
- `AGENT_MAX_IMAGE_PIXELS` — largest pixel area of an image (default 1150000; `0` = unlimited)
- `AGENT_MAX_TOOL_CALLS_PER_SUBTURN` — max tool calls in a single LLM response (default 25; `0` = unlimited)
- `AGENT_MODEL_CONTEXT_TOKENS` — approximate context window for token warnings
- `AGENT_CONTEXT_WARNING_THRESHOLD` — fraction at which to warn, above `0.0` and up to `1.0` (default `0.6`)
- `AGENT_MAX_RETRIES` — retry attempts (default 3)
- `AGENT_RETRY_BASE_DELAY_MS` — base backoff in ms, doubles each attempt, capped at 30s (default 1000)
- `AGENT_OUTPUT_BUDGET_EMPTY_REMEDY` — custom empty-output OutputBudget remedy text (default: built-in empty-output steering)
- `AGENT_OUTPUT_BUDGET_REMEDY_MODE` — OutputBudget remedy mode: `empty_output` or `shorter_response` (default `empty_output`)
- `AGENT_OUTPUT_BUDGET_RAISE_ENABLED` — opt-in auto-raise of max_tokens on OutputBudget feedback retries (default `false`)
- `AGENT_OUTPUT_BUDGET_RAISE_MULTIPLIER` — multiplier applied to the effective max_tokens for a raised retry (default `2.0`)
- `AGENT_OUTPUT_BUDGET_RAISE_CAP` — absolute ceiling for the raised max_tokens (default `32768`)
- `AGENT_REPETITION_GUARD` — enable repetition guard (tool-call + output repetition detection); `true`/`false` (default `true`)
- `AGENT_READ_TIMEOUT_SECS` — HTTP read timeout in seconds (default 120). 0 disables.
- `AGENT_A2A_ENABLED` — the parsed env fallback for `a2a_enabled`, but nothing reads the value it feeds; the `a2a-enabled` value plugins read follows `a2a_enabled` in `config.toml`, see [A2A](#a2a)
- `AGENT_MODE` — execution mode: `tui`, `tty`, or `headless`; it outranks `mode` in `config.toml` and is outranked by `--mode` (see [Execution mode](#execution-mode))
- `AGENT_PLUGIN_PATH` — plugin directory; it outranks `[plugins].path` and is outranked by `--plugin-path`
- `AGENT_ON_PROMPT_BUDGET_TOKENS` — token budget the plugins' `on_prompt` augmentation may fill (default `4096`); it outranks `on_prompt_budget_tokens` in `config.toml`
- `AGENT_SESSION_STORE_TYPE` — `sqlite` or `memory`
- `{PROVIDER}_API_KEY` — e.g. `OPENAI_API_KEY`, `ANTHROPIC_API_KEY` (for providers with direct env naming)

There is no `AGENT_MODEL` env override at runtime; set the default model in `config.toml`. (`agent config init` reads `AGENT_PROVIDER`/`AGENT_MODEL` when generating a starter config.)

## Fixed retry caps

Three turn-executor retry budgets are fixed values. They have no `config.toml` key, CLI flag, or environment-variable override.

| Constant | Default | Behavior |
|----------|---------|----------|
| `MAX_PROVIDER_FEEDBACK_RETRIES` | 3 | Provider feedback retries per user turn for model-correctable failures. Each retry appends one model-facing feedback message to the session memory and re-runs the turn once. |
| `MAX_TURNS_FEEDBACK_RETRIES` | 1 | Max-turns steering retries per user turn. On tool-call budget exhaustion, the executor appends a steering message and re-runs the turn once with a fresh budget before returning the hard error. |
| `MAX_REPETITION_STOP_RETRIES` | 3 | Repetition-stop steering retries per user turn. When the output-repetition guard stops the stream mid-turn, the executor converts the stop into a steering retry (steering notice + steering message + escalation-ladder reset); a stop at the retry cap is terminal. |

## CLI commands reference

```sh
# Configuration
agent config init [--force]                     # generate starter config.toml from env vars

# Model discovery
agent models sync                                # fetch models.dev into the local cache
agent models list [--provider <name>]            # list models from the cache

# Provider auth (OS keychain)
agent provider auth login <name> [--api-key <key>]
agent provider auth logout <name>
agent provider auth status

# MCP auth
agent mcp auth login <server>                    # OAuth device flow
agent mcp auth logout <server>                   # clear stored credentials
agent mcp auth status                            # show auth status for all MCP servers
```

## Examples

### Single provider (OpenAI)

```toml
[models.default]
model = "openai/gpt-4o"
temperature = 0.3
max_context_tokens = 128000

[providers.openai]
api_key = "store:openai"

[providers.openai.models.gpt-4o]
```

### Single provider (Anthropic)

```toml
[models.default]
model = "anthropic/claude-sonnet-4-6"

[providers.anthropic]
api_key = "store:anthropic"

[providers.anthropic.models.claude-sonnet-4-6]
```

### Local Ollama

```toml
[models.default]
model = "ollama/gemma4:31b"

[providers.ollama]
base_url = "http://127.0.0.1:11434"

[providers.ollama.models.gemma4:31b]
```

### Multi-provider

```toml
[models.default]
model = "openai/gpt-4o"

[models.heavy]
model = "anthropic/claude-sonnet-4-6"
max_context_tokens = 200000

[providers.openai]
api_key = "store:openai"

[providers.openai.models.gpt-4o]

[providers.anthropic]
api_key = "store:anthropic"

[providers.anthropic.models.claude-sonnet-4-6]

[providers.ollama]
base_url = "http://127.0.0.1:11434"

[providers.ollama.models.gemma4:31b]
```

### GitHub Copilot

```toml
[models.default]
model = "github-copilot/claude-sonnet-4.6"

[providers.github-copilot]
# No api_key needed — credentials resolve at runtime
# COPILOT_GITHUB_ACCESS_TOKEN / GITHUB_TOKEN is exchanged for a Copilot session key
# A cached OAuth credential is reused, so the exchange runs only when none is stored
# The runtime starts no device flow
# (run: agent provider auth login github-copilot when no cached credential exists)

[providers.github-copilot.models.claude-sonnet-4.6]
```

## Additional parameters

`additional_params` forwards a table of provider-specific keys verbatim into the top-level HTTP request body. Set it per role in the model config:

```toml
[models.default]
model = "anthropic/claude-sonnet-4-6"

[models.default.additional_params.output_config]
effort = "medium"
```

### Gotchas

- **Only a table carries keys** — the value's keys are merged into the top-level request body, so a scalar, a string, or an array has no keys to merge.
- **Do not shadow typed fields** — a `model`, `max_tokens`, or `temperature` key here overrides the typed field on the same request and logs a warning. Set the typed field instead.
- **Applied to every turn** — the value is included in every completion request.

### Controlling thinking depth on Anthropic Sonnet 4.6

Sonnet 4.6 uses **adaptive thinking** — the model decides when to think. Control thinking depth via `output_config.effort`:

```toml
[models.default]
model = "anthropic/claude-sonnet-4-6"

[models.default.additional_params.output_config]
effort = "medium"
```

Effort levels: `low` (fastest, fewest tokens) · `medium` (recommended for agents) · `high` (default if omitted) · `max` (highest capability)

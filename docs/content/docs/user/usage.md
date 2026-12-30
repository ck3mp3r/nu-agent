+++
title = "Usage"
weight = 1
draft = false
template = "docs/page.html"

[extra]
toc = true
+++

## Modes

The runtime mode is resolved from three inputs and a built-in default. Highest first: `--mode`, then `AGENT_MODE`, then the `mode` key of `config.toml`, then the built-in `tui`. It is never inferred from the terminal, and the default is `tui` on both entry points:

| Mode | Surface |
|------|---------|
| `tui` (default) | Full-screen interactive terminal UI: transcript, input pane, pickers, permission cards. |
| `tty` | Interactive plain-text prompt and the same transcript as text. Without a terminal it renders one single turn with no composer. |
| `headless` | Non-interactive standing log of A2A activity — the container mode. Served by `agent a2a`. |

The `tty` mode needs the cargo feature `tty`: build it with `cargo build -p agnt-cli --features tty`.

The `tty` mode is experimental. Its surface and behavior can change in any release.

```nu
agent                     # TUI when nothing names another mode
agent --mode tty          # plain-text prompt
AGENT_MODE=headless agent a2a   # the container entry point: a standing A2A log
```

A single-turn run is a `tty` run, so a piped or positional prompt names it:

```nu
"What is Rust?" | agent --mode tty
agent --mode tty "What is Rust?"
```

Naming `tui` in a pipe or a redirect fails with an error instead of falling back to another mode, and so does a prompt handed to the TUI, which reads its prompts from its own input pane. `agent a2a --mode tty` hosts the interactive prompt loop over the A2A context, so it needs a terminal to read keys from: without one it is refused by name, and `--mode headless` is the entry point that needs none.

The interactive `tty` loop mirrors the TUI's structure in text. It opens with a startup banner centered on the terminal width, then a rounded input frame whose first column is the mode indicator (`❯ `), with the draft and its `▏` caret inside the border and wrapped by display columns. A picker or a permission card takes that frame's place while one is open — the composer is not drawn under it — and the block is bottom-anchored: its last row stands on the row the frame's bottom occupied, directly above the status line. The identity line — busy glyph, agent, model and usage tail — sits under either, with the branch and the working path at its right. The banner is painted once; the composer, the picker and the identity line repaint in place on every key. A running turn's spinner steps through `◐◓◑◒` once every 150 ms on the loop's own beat, so a silent turn still animates, and a persona that names an icon draws it beside its identity in the agent segment. The usage tail is always drawn: a session no call has settled for yet reads `0`, or `0 (0%)` once the model's window is known. The right end is never dropped: when the branch and the path do not fit beside the left end they move to a second row of their own, right-aligned under it. The terminal cursor is hidden for the whole session, as it is in the TUI, and shown again on every way out: the caret inside the frame is the only thing that moves.

The headless log is a signal ladder, and the rung is what `-v` selects. At the default it carries the signals alone: the boot row, each turn's prompt and attribution, the answer in full, the task terminators (id, outcome, duration), the turn-end row, permission refusals, compaction, and errors. `-v` adds the tool call summaries — the call lines, name and outcome, with no payload — and one summed token row per turn. `-vv` adds the full content: the result or diff body under its settled row, and the pending call's preview card — a body the card already drew is not printed twice. `-q` still silences everything, in every mode. The interactive surfaces are not on the ladder: TUI and TTY draw every row at every verbosity.

The conversation is part of that stream. Each turn opens with the incoming prompt as a `[user]` row, under it the turn's attribution (`▶ turn started (task=<id>)`), and the answer prints as an `[assistant]` block: the marker rides the block's first row and the rows follow as the markdown projection closes them, with the last row landing when the call settles. A markdown table is one block and paints whole, at the width the log is read in, once a line under it closes it — or at settle when the answer ends with it — so its columns never move on screen. A one-row answer therefore appears at settle rather than while it streams, and it never disappears. The thinking rail prints no row in the standing log — its duration is the turn's, which the terminators already carry — and the interactive surface keeps its live rail.

A headless run opens with one boot row — `agent=<name> ready url=<bound url>` — drawn once the harness is complete: the server bound, the runtime built, the plugins loaded, and the peer channels bridged. A failed bind exits with the startup error and never prints it, so the row means the agent can serve a peer task.

The bound port also answers two probes for container deployments, and neither needs an A2A request header: `/health` is liveness and answers `ok` as soon as the listener accepts, while `/ready` answers `503 not ready` until the boot row's own seam is reached and `200 ready` from then on. Point a `readinessProbe` at `/ready` and a `livenessProbe` at `/health`; the same seam flips both the row and the probe, so a ready probe and a printed row mean the same thing. `-q` suppresses the row, never the probe.

`--log-format` selects the line shape. Headless defaults to `json`: one object per line, with a fixed key set — `ts`, `level`, `event`, `agent`, `task_id`, `tool`, `outcome`, `duration_ms`, `tokens`, `content` — so a collector indexes fields instead of parsing prose, and a fact no record carried is `null`. The events are `boot`, `turn_started`, `tool_started`, `tool_completed`, `assistant_message`, `turn_completed`, `task_completed`, `task_failed`, `permission_denied`, `compaction`, `warning`, and `error`; `level` and `outcome` are drawn from the same enumerated variants. The `assistant_message` line carries the response text whole; a tool line carries its result body only where the verbosity opens that content. Pass `--log-format text` for the rows above. The flag serves the headless log: `--mode tty` is refused when it carries the flag, because the transcript that surface paints is text by definition, and the TUI has no log surface at all.

## Basic

```nu
"What is Rust?" | agent --mode tty
```

Input can be:

- plain string
- record with `prompt` (and optional `context`)

```nu
{ prompt: "Summarize", context: "short bullets" } | agent --mode tty
```

## Common flags

```nu
# Override model for one call
"quick answer" | agent --mode tty --model "ollama/gemma4:31b"

# Quiet mode (suppress non-essential progress UX)
"debug this" | agent --mode tty --quiet

# Progressive verbosity on the plain-text surface
"debug this" | agent --mode tty -v
"debug this" | agent --mode tty -vv
"debug this" | agent --mode tty -vvv
```

## Tools

```nu
# Closure tools
let tools = {
  now: {|| date now | format date "%Y-%m-%d %H:%M:%S" }
}
"what time is it" | agent --mode tty --tools $tools
```

## Agent personas

Load instructions and configuration from persona files using `--agent`:

```nu
"implement the feature" | agent --mode tty --agent coder
```

Persona file resolution (first match wins):
- `.agents/<name>.md` (project-local)
- `$XDG_CONFIG_HOME/nu-agent/agents/<name>.md` (global, usually `~/.config/nu-agent/agents/`)

`NU_AGENT_CONFIG_HOME` re-roots the global candidate with the whole config tree; a debug build uses `nu-agent-dev` as the app directory. See [Paths](@/docs/user/configuration.md#paths).

### Front matter keys (optional YAML)

```yaml
---
name: coder
description: Development agent focused on implementing features
model: anthropic/claude-sonnet-4-20250514
temperature: 0.2
max_tokens: 8192
max_tool_turns: 20
max_tool_calls_per_subturn: 3
max_tool_result_bytes: 50000
additional_params:
  thinking: disabled
permissions:
  "*": "ask"
  "read": "allow"
  "c5t_get*": "allow"
---

# Your agent instructions here
```

All front matter keys are optional:
- `name` — agent identity (overridden by `--name` flag)
- `description` — persona summary shown in `agent list`
- `model` — model role name or literal `provider/model` (resolved via `models` map; overridden by `--model` flag)
- `temperature` — response creativity, 0.0–2.0 (overridden by `--temperature` flag)
- `max_tokens` — maximum tokens to generate
- `max_tool_turns` — maximum tool execution turns per conversation turn
- `max_tool_calls_per_subturn` — maximum tool calls per LLM sub-turn
- `max_tool_result_bytes` — maximum bytes per tool result before truncation; 0 = unlimited
- `additional_params` — provider-specific parameters (e.g. `thinking: disabled` for Anthropic)
- `permissions` — authorization overlay (overridden by `--permissions` flag)

**Precedence:** CLI flags > front matter > config.toml

### Examples

```nu
# Use persona as-is
agent --agent researcher

# Override persona's model
agent --agent coder --model openai/gpt-4o

# Override persona's name
agent --agent coder --name "bob"

```

## Model roles

Configure named model roles in config.toml:

```toml
[models.default]
model = "openai/gpt-4o"

[models.heavy]
model = "anthropic/claude-sonnet-4-6"
```

Then reference roles by name in agent persona front matter:

```yaml
---
model: heavy
---
```

When a persona's `model` names a role you defined (no slash), it resolves to that role's model from config.toml. If your persona needs a specific model that isn't in the map, use the full `provider/model` identifier instead:

```yaml
---
model: openai/gpt-4o-mini
---
```

CLI `--model provider/model` overrides all resolution and is used as-is.

Any of these values may carry a reasoning effort suffix: `provider/model#<word>`. It works the same on the `--model` flag, in a `[models.<role>]` value, and in persona front matter; the model picker's second popup produces the same suffix.

```yaml
---
model: openai/gpt-5.4#low
---
```

`none` is the off-setting, not an effort level: `model: openai/gpt-5.4#none` turns reasoning off. The level words, their per-provider behaviour, and each provider's default when no effort is sent are in [Configuration → Reasoning effort](@/docs/user/configuration.md#reasoning-effort).

A model neither the models cache nor rig's built-in catalog describes — most local-server models — is refused at startup when a `#` suffix rides it, with an error naming the fix: use the bare `provider/model` there.

Resolution rules:
1. **Role name** (e.g. `model: heavy`, no slash, matches a key in `models`) → resolves to that key's value
2. **Literal** (e.g. `model: provider/model`, contains slash) → used as-is
3. **Unknown role** (no slash, not in the map) → error at startup
4. **No `model:` field** → falls back to `models.default`

## Model pricing

Every model the runtime can serve resolves a price through one ladder. The
ladder runs once, when the model binding is constructed, and the resolved
prices ride the model's wire facts. The cost hook reads them; it holds no
rung logic of its own.

Outcomes, highest precedence first:

1. **Endpoint-reported** — the provider's own reply states the cost. This is
   authoritative and always wins.
2. **User-configured pricing** — a `pricing` block on the model's config
   record. The user stated what they pay, so it wins over the shipped rate.
   See [Per-model pricing](@/docs/user/configuration.md#per-model-pricing).
3. **Own cache row** — the model's own row in the local models cache
   (`agent models sync`) lists a cost.
4. **Residual** — nothing prices the model. The call stays tokens-only.

The cache row reads the same cache the model picker renders, so the price a
session computes and the price the picker shows come from one source.

There is no cross-vendor borrowing: a model id priced only under another
section stays tokens-only unless the block declares that section as its
`catalog`.

Pricing is per **model id**, not per wire. The vendor whose wire serves the
model scopes only the base spec's shape — the modalities and compatibility
the built-in model catalog lists for that vendor. The price comes from the
ladder over the models cache, keyed by the model id and the block's declared
cache section. A provider block named for a reseller therefore prices from the
section it declares: a block named `ollama-cloud` that serves through the
openai wire (`provider = "openai"`, `base_url = "https://ollama.com/v1"`)
prices its models from the `ollama-cloud` section, even though the wire
reports `openai`.

### Provider names and the cache

The cache stores models.dev provider keys. A config block reaches its section
through `catalog`; without it, the block name is its own section key. There is
no name mapping, so a block named `ollama` reaches no section unless it
declares `catalog = "ollama-cloud"`. See
[The models cache](@/docs/user/configuration.md#the-models-cache).

### The Ollama caveat

`ollama` reaches no cache section, so its models stay tokens-only. Declare
`catalog = "ollama-cloud"` and the block prices from that section, whose
rates are Ollama Cloud list prices for those model ids. A local Ollama server
is not billed those rates, so the session cost line then reads as if the
tokens were billed at cloud list prices.

### The residual

A model no rung prices stays tokens-only. The existing signals say so
explicitly: the model picker leaves its price column blank, and the session
cost line shows tokens alone, or a figure ending in `+` while any call was
unpriced. The residual classes are:

- a model id the cache lists with no cost — a local Ollama classic whose id
  no hosted vendor uses is the common case;
- a model the cache does not list at all, or one whose block declares no
  `catalog` and whose name is not a cache section key.

A blank price is never invented. If a model you use lands in the residual,
run `agent models sync` first — a newer cache may price it — or set a
`pricing` block for it in config.toml.

A reply that reports no input or output token count also stays tokens-only:
the rates apply to those counters. A missing `total_tokens` never blocks a
price — some endpoints omit it, and the total is not what the rates
multiply.

A session whose calls are only partly priced shows the summed price with a
`+` suffix. That happens when a call reports cache tokens the model's row
lists no rate for: the known parts are summed, and the `+` says the figure is
a lower bound.

### What the status bar's figures measure

The two figures the status bar shows side by side carry different scopes. The
token figure — `12.3k`, with a percent of the context window beside it when the
model reports a window — is the arriving session's history: what that session's
own turns reported, placed by the replay when the surface switches into it. The
dollar figure after the `·` is cumulative across sessions on this surface: a
session switch and `/new` both leave it alone, and only a live priced call adds
to it. A replayed history's calls carry no price, so switching into one puts the
`+` lower-bound marker on the figure; the marker adds no money. Switching into
the same history repeatedly adds nothing to and removes nothing from either
figure: the token figure re-places, the dollar figure holds.

When the wire reports a reasoning-token count, the token figure carries it
alongside: `12.3k · 480 thinking`. A call that reports none adds no segment, so
the figure never shows an invented zero.

## Syntax highlighting

Code fences, edit diffs, and code cards render token channels for the languages
on the highlight list. A language outside the list renders plain tokens.

The built-in list covers rust, python, go, js, ts, json, yaml, toml, bash, sql,
c, cpp, ruby, diff, nu, and nix. Widen or narrow it in `config.toml`:

```toml
# Every language syntect carries.
highlight_languages = ["all"]

# Or exactly these.
highlight_languages = ["rust", "python", "markdown"]
```

See [Configuration](@/docs/user/configuration.md#highlight-languages) for the full rules.

## Tool authorization (permissions DSL)

Authorization uses a **map-style** `permissions` DSL (not a rules array).

Only CLI surface for policy override is `--permissions` (structured record/object).

```nu
# Build per-run overlay in Nu and pass as a record
let permissions = {
  "read": "deny"
  "nu": {
    "command": {
      "kubectl delete *": "deny"
      "*": "ask"
    }
  }
}

"review this command" | agent --permissions $permissions
```

Canonical shape:

```toml
[permissions]
"*" = "ask"
read = "allow"
"c5t_get*" = "allow"

[permissions.nu.command]
"kubectl delete *" = "deny"
"*" = "ask"
```

### Supported values

- global baseline: `"*": "allow|ask|deny"`
- tool pattern actions: `"read": "allow"`, `"c5t_get*": "allow"`
- nested `nu` map with explicit `command` key only:
  - `"nu": { "command": { "<pattern>": "allow|ask|deny" } }`

Unknown nested fields under `nu` are rejected with deterministic diagnostics.

### Deterministic precedence

Decision order is fixed:

1. global baseline
2. tool override
3. nested `nu.command` override

For `nu.command` matching, runtime normalizes commands by:

- trimming leading/trailing whitespace
- collapsing internal whitespace runs to one space

If `nu.command` is missing/unreadable, behavior deterministically falls back
to inherited tool/global decision with diagnostic metadata.

If nested `"*"` equals inherited decision, it is a valid no-op and reported via
deterministic diagnostics metadata.

### CLI overlay merge semantics

Effective policy is built once at startup using additive overlay:

1. base: `config.agent.permissions`
2. overlay: CLI `--permissions`

Merge rules:

- overlapping leaf/action keys: CLI wins
- non-overlapping config keys: retained
- nested maps (for example `nu.command`): deterministic key merge

Malformed CLI overlay fails fast with explicit key-path diagnostics.

Startup emits a compact policy diagnostic summary:

- `permissions policy: overlay_active=true|false global=<action> tool_rules=<n> nu.command_rules=<n>`

### Ask flow and session grants

Ask hook choices are:

- `allow_once`
- `allow_always` (session-only; reset on restart)
- `deny`

`allow_always` grants are **session-only** and scoped to the approving tool
context (tool/source/mode scope), not global across unrelated tools.

Within a running session, later calls in the same scoped tool context can reuse
that grant. Restarting the plugin/session clears all `allow_always` grants.

### Interactive permission prompt behavior (TUI)

When a tool call resolves to `ask` in TUI mode, execution pauses at the
authorization boundary until a decision is submitted. The tool handler is not
invoked while waiting.

The permission ask UI is rendered as a compact **inline permission card**
attached to the active tool call display in transcript space (not a large
blocking modal).

The card includes request context (`tool`, `source`, optional `mode`), matched
rule metadata, summary, and `request_id`.

Exact keybindings:

- `a` => `allow_once`
- `A` => `allow_always` (session-only)
- `d` => `deny`

`Esc` is not a card key. With a card up, `Esc` behaves as usual: in insert
mode it exits to normal mode, then an expanded thinking rail folds back to its
one-liner, and otherwise it arms the turn-cancel confirmation. The card stays up
while the confirmation is armed; a confirmed cancel auto-denies the pending
request and closes the card.

Safety semantics:

- Decision timeout: an unanswered card auto-denies after `decision_timeout_secs` (default 60s, `0` waits forever); the tool is skipped and the turn continues
- Stale/unknown decision submissions => ignored
- Rule-identity mismatch submissions => ignored
- Prompt handling remains deterministic and non-blocking for overall UI loop

How the permission card renders:

- Prompt content is rendered as an **inline transcript card** anchored to the related tool row (not a blocking modal).
- Permission decision controls are rendered as a one-line card in the composer's box while an ask is open: the decision keys `[a] allow once  [A] allow always  [d] deny` fill the box's single content row. The allow keys and the deny key wear distinct theme inks, the allow labels wear the meta ink, and the card shows no request text — the serialized command never reaches the composer, and the request's narrative stays in the transcript's tool-call card.
- Viewport fitting preserves a required permission-context row while ask is active; manual user scroll override disables auto-recentering jitter but keeps required-row preservation state.

Transcript gutters (columns are list-local; column 0 is the transcript list area's first column):

- User messages render a dotted `╎` rail at column 0 on the first row and on every wrapped row; the text starts at column 2 (the cog column).
- A user turn that recorded its identity closes with a footer: one blank margin row inside the block, then the right-aligned, dimmed `agent · model · stamp` composition, clipped to the content budget. A turn that recorded no fact draws none, an empty or whitespace identity counts as no fact and leaves no separator behind, and an assistant reply never carries one — the footer describes the prompt that was sent. The interactive TTY loop echoes the prompt block it dispatches with the facts the loop holds — the agent and model identity the session runs as — and leaves the stamp to the record, so a turn that does publish the prompt's record adds the stamp segment to the footer row the echo already drew and never a row: the block keeps its shape as the turn starts and settles.
- Assistant prose starts at column 2 and carries no rail.
- Tool, compaction, and system rows keep the two-column cursor slot: the marker glyph (`⚙`, `≡`, `·`) sits at column 2 and the text starts at column 4, on the first row and on every wrapped row.
- Every lane's marker paints its lane accent dimmed, on both surfaces: the mark is rail chrome, so its dim belongs to the marker and never to the entry's text — a muted or meta span keeps its slot and no dim.
- The banner is the pane's boot chrome, not a transcript row: it is painted above the plan, and the block closes on one empty row of its own, so the plan's first row stands one row under the logo. The chrome is the scrollable surface's first rows, so it leaves the viewport as the transcript grows past it — scrolled off row by row like a first item, never pinned above the scrolled plan — while a transcript shorter than the pane still bottom-aligns with the logo just above the input box. A pane that opens with no banner paints none of it, and the clear a new session runs takes the banner with the rows it clears.
- Every entry keeps a two-column right margin: the wrap budget stops short of the list area's right edge, so no line writes into its last two columns. A painted surface — the user turn's background or a display's code surface — still spans the full list width.
- A transcript closes on the last entry's own margin: when the last entry is a user turn the frame ends with one blank row that carries the block's surface and its `╎` rail, and every other family closes flush. The blank rows between entries are the shared planner's pair table, so the pane and the ANSI transcript end at the same row.

Nu command rendering:

- A tool call row starts with the tool name, and what follows depends on the call. A builtin with a shaped line keeps it — `edit` names its path, `read` its window, `glob` its pattern, `grep` its query, `http` its URL, `nu` its command — and the `nu` call line carries `⌛︎ {requested}s` — the bound the command runs under, the call's `timeout_seconds` argument or the 120-second default — while the command runs live, from dispatch through the wait at the permission gate, and the measured time the command took once the call settles; a replayed session shows neither; the row reads the same on every surface — the TUI pane, the ANSI drawer, and the plain baseline — because the entry composes it once. The command itself renders only in the entry's display body below it. A tool with no shaped line of its own — a plugin or an MCP tool — shows its arguments as the muted, truncated summary, unless the entry carries content: a permission card or the completion body takes that place, and the row is then the tool name alone (`render_mermaid`), because the content below already says what the arguments would have. The name carries the tool lane's emphasis style; the payload carries the muted style. A call with a shaped line of its own is two rows whether or not a body stands under it, and so is a call that draws no body: the tool name on the first, and the drawer's `→` arrow with the payload on the second, the arrow in the status-glyph column and the payload under the tool name (`  ⚙ ✓ read · ⏱ 1.2s` over `    → a.rs`; the `edit` diff preview keeps its body under that payload row) — one composition, so the pane, the ANSI drawer, the plain baseline, the tty transcript view, and the live running row all split the same way. Every settled tool call that the producer measured — any kind, plugin and MCP tools included — carries its elapsed time as one muted segment `⏱ {measure}` (`9ms`, `1.2s`, `1m05s`): on a two-row rail it stands on the name row after a ` · ` separator, and an unmeasured call — a running one, or a replayed session that keeps no timing — carries none and leaves no separator behind; the one-row identity rail takes that same bullet behind the name, where no arrow does (`render_mermaid · ⏱ 1.2s`, or the name alone when unmeasured). The `nu` rail naming a command keeps one row and one timing segment behind that bullet: `nu · ⌛︎ 30s` while the command runs live, and `nu · ⏱ 5ms` once the call settles with its measure — never a second one; a settled `nu` call that carries no measure, and a replayed one, is the name line alone (`⚙ ✓ nu`), and a `nu` call naming no command takes the arrow and splits like any other call. An anonymous call — one whose name is empty — has no name for a bullet to sit beside, so it keeps one arrowed row with any measure directly behind the arrow (`→ ⏱ 40ms {summary}`).
- A tool call is one transcript entry for its whole life. The entry holds a gate preview and a completion result, and the body renders whichever is present, `result.or(preview)`. A body carrying code or diff content paints on the code surface with one blank padding row above and below, inside the entry's own rect: the command or the diff is never a companion block, and the call row never carries a background or a margin row.
- When the agent calls the `nu` tool, the command renders as a syntax-highlighted block (language `nu`) under the tool row. While the call waits at the permission gate the body is the preview, built from the tool-call arguments alone — nothing executes before you approve. The preview arrives before the decision; at completion the result takes over the same slot, and the preview persists when the completion carries no display.
- The edit tool's diff display renders in the same code surface. Each diff body line carries a muted line-number gutter (old and new columns) followed by the syntax-highlighted code body, on a line-level tint: added lines take the theme's dimmed diff-add tint, removed lines the dimmed diff-remove tint, and context lines stay untinted. Hunk headers (`@@`) are bold in the notice tone; file headers (`---`/`+++`) and the no-newline marker render as muted meta rows.
- Consecutive bare tool entries carry no separator row: two calls whose bodies do not band are flush. One blank row stands after a card — an entry whose body carries code or diff content — so two cards read as two cards rather than one merged band. A tool entry next to assistant prose keeps one separator row, in either order. A padding row on the frame's first or last row is clipped, so the frame opens and closes on content rows.
- Other tools keep their existing previews (edit shows a diff, nu shows the command, a plugin tool that declares `preview` shows its card) or none. A card whose plugin tool also declares `redraw` follows the terminal it is drawn into: once a resize settles, and on a theme change, the plugin renders that `preview` again under the new width and palette, and the refreshed card replaces the one on the call in place. By the user's ruling of 2026-12-05, it does not matter whether the gate was approved — a card whose call has since settled re-renders too. The refresh is live-only — nothing is written — and it reaches only a card the plugin renders: a builtin's card and a plugin tool that declares no `redraw` keep the card they were drawn with, and a re-render that answers nothing leaves the last card in place. The result data of a settled call stays frozen; only the preview view re-derives.

Lifecycle events emitted by runtime/UI path (all delivered on the single `ui_event` bus channel):

- `PermissionRequested`
- `PermissionDecisionSubmitted`
- `PermissionDecisionTimedOut`
- `PermissionDecisionIgnored`
- `PermissionRequestCancelled`
- `PermissionAutoResolved`

### Interactive ask in the TTY loop

A `tty` run with no prompt and a terminal hosts the prompt loop, and a call the
policy marks `ask` opens a gate block in place of the prompt line:

```text
[permission] {"path":"src/plan.rs"}
  a allow once · A allow always · d deny
```

- `a` => `allow_once`
- `A` => `allow_always` (session-only)
- `d` => `deny`
- `Esc` collapses the block without answering: the ask then ends at the decision timeout and the call is denied
- Decision timeout: an unanswered gate auto-denies after `decision_timeout_secs`; the tool is skipped and the turn continues
- The block shows the call's summary, and under it the preview the call's producer computes: an edit's proposed diff, the `nu` command the call would run, or a plugin tool's card. A call whose producer computes no preview draws the summary alone

A single-turn `tty` run (a positional or piped prompt) has no loop to ask, so its
`ask` resolves to deny; see the fallback below.

### Non-interactive ask fallback

In non-interactive mode (`stderr` mode), a tool call the policy marks `ask` resolves to deny. No prompt is shown, the tool is skipped, and the turn continues.

There is no separate key for it: `ask` is a policy action everywhere, and the non-interactive resolver converts it to deny. To allow a call in that mode, allow it in the policy itself:

```toml
[permissions]
"*" = "allow"
```

- fallback (policy action `ask`): `deny`
- to allow a call: an explicit `allow` on the tool, or on `"*"`
- an invalid action value is reported as a diagnostic and ignored, so the rest of the policy stays in force

## Built-in tools

The agent exposes the following built-in tools (no MCP server required):

**Filesystem:**
- `read` — read a file by content kind: a text window with its version token, an image's header facts, or unsupported with a reason; the face numbers text lines and names the window's version token
- `edit` — rewrite a read window, search/replace, or create a file

**Search:**
- `grep` — recursive regex search (ripgrep-style)
- `glob` — file glob matching

**HTTP:**
- `http` — fetch URLs, markdown extraction from HTML

**Skills:**
- `skill` — load skill content by name from local or home skill roots

**Shell execution:**
- `nu` — stateless Nushell command execution (NOT bash/sh/zsh). The result is plain text: one block holding what the command wrote to stdout, and a second block only when it wrote to stderr. A non-zero exit fails the call and shows the same stream text, followed by a final `Exit code: N` line. Tables render as plain space-separated columns, and a `| to json` pipe turns structured data into JSON instead of rendered text.

  The `nu` rail shows the bound the command runs under while the call is live,
  and the time it took once the call settles. A live `nu` call naming a command
  reads `⌛︎ {requested}s` — the call's `timeout_seconds` argument, else the
  120-second default — from dispatch through the wait at the permission gate;
  the settle swaps it for `⏱ {measured}`, for example `⏱ 1.2s`. There is no
  live counter and no start marker. A replayed session shows neither: the rail
  is the name alone (`⚙ ✓ nu`), because a restored log keeps no timing, and so
  is a settled call whose measure is absent. The command still renders in the
  block under the rail. A call whose arguments name no command keeps the
  arrowed JSON summary instead.

**Code analysis:**
- `ast` — inspect source code through a tree-sitter grammar. The `mode` field selects the walk: `query` (run an S-expression query), `nodes` (list nodes of one type), `refs` (find every identifier occurrence of a name by text equality over the grammar's `identifier` and `type_identifier` nodes, the declaration's own name included), `tree` (dump the S-expression parse tree), `outline` (list a file's definitions as a hierarchy with positions), `definitions` (list those declarations flat with their declaration headers)

  Every mode requires `path` and `language`. `language` must match an installed tree-sitter grammar (e.g. `rust`, `python`, `go`). See [Configuration](@/docs/user/configuration.md) for full setup instructions.

  `limit` caps the results a walk keeps and `offset` pages through them. `offset` is 0-based (0 = no skip = first result); result positions display 1-based. Defaults: query 100, nodes 200, refs 100, outline 1000, definitions 1000; the pre-paging name `max_matches` is accepted as `limit`. A page reports the exact total and sets `truncated` when the sequence continues past it; the count line reads `matches 101-200 of 534`, and an empty page reads `matches 0 of 534`. Result order: query matches in cursor order, refs occurrences in walk order, nodes in walk order, outline and definitions in pre-order source order. Page against an unchanged file: the sequence shifts if the file changes between calls, and each page costs a full pass.

  A directory `path` is walked by `query`, `nodes`, `refs`, `outline` and `definitions`: the walk respects gitignore, parses only files whose extension maps to `language`, skips a file it cannot read or parse (counted in `unreadable`), and reports the parsed `files`. Each result line is prefixed `{file}:{row}:{col}: `. `tree` reads one file and errors on a directory.

  ```json
  {"mode": "query", "path": "src/main.rs", "language": "rust", "query": "(function_item name: (identifier) @name)"}
  {"mode": "nodes", "path": "src/main.rs", "language": "rust", "node_type": "function_item"}
  {"mode": "refs", "path": "src/main.rs", "language": "rust", "name": "Config"}
  {"mode": "tree", "path": "src/main.rs", "language": "rust", "max_depth": 3}
  {"mode": "outline", "path": "src/main.rs", "language": "rust"}
  {"mode": "definitions", "path": "src/main.rs", "language": "rust"}
  ```

These names are unprefixed and exact. There are no builtin aliases like
`fs__read` or `tool__edit`.

### Filesystem tool permission gating

`read` is non-mutating and **bypasses** the permission system entirely — it is always allowed.

`edit` is filesystem-mutating and **requires permission approval**, exactly like MCP or closure tools. Use the permissions DSL to control its behavior per persona:

```nu
# Developer persona — allow edit without prompting
permissions:
  "*": "ask"
  "edit": "allow"
```

```nu
# Researcher persona — deny all writes
permissions:
  "*": "ask"
  "edit": "deny"
```

```nu
# Default (safe) — prompt before every edit
permissions:
  "*": "ask"
```

Via CLI:

```nu
# Allow edit for this run
let perms = { "*": "ask", "edit": "allow" }
"refactor the code" | agent --permissions $perms
```

The default for unmatched tools is `ask` (interactive prompt in TUI, deny in non-interactive mode).

### Contracts

- `read` is non-mutating and answers by content kind. A text file returns the
  content plus metadata, including `version` (content hash token). An image
  returns its path, kind `image`, `width`, `height`, `bytes` and `media_type`.
  Anything else returns kind `unsupported` with a reason, as a success result and
  not an error. The token covers exactly the lines the call returned: a windowed
  read returns that window's token, and a full read returns the whole file's.
- `edit` is a mutating operation. `operation.type = "range"` **requires**
  `expected_version`: the `version` the read returned for that exact window.
- `search_replace` needs no version. The search string is the guard, so it is
  matched against the file as it stands. A call that passes `expected_version`
  with `search_replace` is an error: `expected_version applies only to
  operation.type = 'range'`.

### `read` example

```json
{
  "tool": "read",
  "arguments": {
    "path": "src/lib.rs",
    "offset": 1,
    "limit": 120
  }
}
```

`offset` is a 1-based line number: `offset: 1` names the first line. Omit
`offset` to read from the first line. `offset: 0` is rejected — there is no line
zero.

The model reads a numbered face, not raw text:

```
src/lib.rs: lines 9..11 of 120 (version <window-token>)

 9: pub fn old_name() {
10:     todo!()
11: }
```

The header names the path, the range shown, the file's total lines, and the
token that guards the window. Every content line carries its 1-based number,
right-aligned to the width of the last number, then `": "`. The bytes after the
prefix are the file's own — terminators and trailing whitespace included. A
window that showed no line names its cause instead of a range.

`<window-token>` is a hash of exactly the lines this call returned. A windowed
read never returns a full-file hash: to edit other lines, read that range first
and use the token it returns.

Response fields:

- `content` — the window, terminators preserved
- `total_lines` — the file's line count
- `offset`, `limit` — the request, echoed
- `version` — the window's token

A text answer carries no `kind` field. An image answers one JSON block instead:

- `kind` — `"image"`
- `width`, `height` — the pixel size read from the file header
- `bytes` — the file's byte length
- `media_type` — `png`, `jpeg`, `gif` or `webp`

The model reads one line: `a.png: image png 640x480 (12345 bytes)`. An image
whose header names no size answers the unsupported shape, with a reason naming
the unreadable header.

The image file also carries its bytes as an image block the model receives.
Each image block is fitted to the image budget before it is sent: an image over
the edge (`max_image_edge_px`), the pixel area (`max_image_pixels`) or the byte
cap (`max_image_bytes`) is downscaled and re-encoded, and a note names the change
(`image resized 40x20 → 10x5 to fit budget`). An image that cannot be decoded, or
one in a format the runtime does not handle, sends no image block and adds one
note stating the reason (`image not sent: …`). An image block does not count
against `max_tool_result_bytes`: that key bounds the text face alone. When a
too-long text face truncates, the image blocks ride after the truncated text
block unchanged and in their original order.

A file that is neither text nor an image answers the success result
`{"path": "a.bin", "kind": "unsupported", "reason": "not a text or image file"}`.
The model reads one line naming the path and the reason, with no line count.

The text test reads only the first 8192 bytes, so a file that starts as text
and carries invalid UTF-8 past that window is not returned as text: it answers
the unsupported shape with the reason `the text is not valid UTF-8`.

### `edit` canonical contract (preview/apply)

`edit` uses a single stable contract with explicit mode:

- `mode: "preview"` computes validation + planning + diff without writing.
- `mode: "apply"` uses the exact same validation + planning semantics, then writes if allowed.
- The `operation` block is required and supports types `search_replace`, `range` or `create`.

Canonical search/replace request shape:

```json
{
  "tool": "edit",
  "arguments": {
    "path": "src/lib.rs",
    "mode": "preview",
    "operation": {
      "type": "search_replace",
      "search": "old_name",
      "replacement": "new_name",
      "match_mode": "literal",
      "occurrence": "first"
    }
  }
}
```

A search/replace needs no `expected_version`: the search string is the guard.
The call matches it against the file as it stands, and writes only when it
matches.

Stable response envelope fields:

- `proposal_id` (currently `null` in this slice)
- `applied` (bool)
- `would_change` (bool)
- `diff` (deterministic diff text for this plan)
- `stats` (deterministic counters)
- `diagnostics` (always empty; see below)

Diff/newline semantics:

- Diff rendering is deterministic for identical input snapshots and operation plans.
- Paths in diff headers are stable (`--- a/file`, `+++ b/file`) for edit contract parity between preview/apply.
- Newline model preserves source line endings (LF/CRLF) in emitted line payloads.
- EOF newline transitions use unified-diff marker `\\ No newline at end of file`.
- Large diff output is bounded and can include a truncation marker with omitted-count metadata while preserving full summary stats.

Diagnostics: the envelope keeps a `diagnostics` array, and every current form
answers it empty. An edit that refuses fails the call with a plain-text
sentence; a `create` preview that finds its target already present answers the
envelope with `conflict: true` and no diagnostic.

What a refused edit says:

- A search/replace whose search string is absent fails the tool call, and the
  sentence tells the model what to do next. When the replacement is already in
  the file, it names the line the change landed on:
  `edit no change: the replacement is already present at line 84 — the edit is already applied`.
  Otherwise it shows up to three of the closest lines, numbered as the read
  face numbers them: `search string not found; closest lines: 42: … | 87: … | 120: …`.
  A regular-expression miss keeps the plain sentence.
- A `range` edit fails with the current lines of that range, numbered, when the
  window's token does not match — or when the window changed before the write.
- A `create` on an existing target fails with `already exists`.
- The permission gate shows no diff block for a refused plan — there is nothing
  to approve, so the prompt renders bare.
- The failed disposition marks the tool row as failed (`✗`) in the TUI and the terminal instead of done, and draws no diff card: the row carries the failure sentence alone.

### `edit` with `operation.type: "range"` (rewrite a read window)

Read the lines first. A range edit replaces exactly the window the read
returned, and its guard is that read's `version`.

```json
{
  "tool": "edit",
  "arguments": {
    "path": "src/lib.rs",
    "expected_version": "<version-from-read>",
    "operation": {
      "type": "range",
      "range": "10-12",
      "replacement": "fn new_name() {\n    todo!()\n}\n"
    }
  }
}
```

- `range` is inclusive and 1-based: `"10-12"` names lines 10, 11 and 12. Spaces around the dash are allowed.
- The range must equal the read window. A token from another window does not match, and the call fails with the current lines of that range, numbered.
- `replacement` may hold fewer lines than the range — an empty string deletes it — or more.
- The window is hashed again immediately before the write. If those lines changed in between, the write is refused with the refreshed numbered lines.
- The answer's `new_version` is the token of the new window, so a follow-up edit of the same lines needs no read.
- A range outside the file fails with its line count: `invalid line range 10-90: the file has 42 lines …`.

### `edit` with `operation.type: "create"` (new file creation)

To create a new file, use `operation.type: "create"` with a `content` field:

```json
{
  "tool": "edit",
  "arguments": {
    "path": "src/new_module.rs",
    "operation": {
      "type": "create",
      "content": "// New module\npub fn hello() {\n    println!(\"hello\");\n}\n"
    }
  }
}
```

Notes:

- `expected_version` is not needed for create operations.
- If the file already exists, the call fails with an `already exists` conflict error. Use `search_replace` instead.
- Parent directory must exist. The tool does not create intermediate directories.

### The read -> edit loop

The pair is built for one loop, and it needs no extra pass:

1. `read` the lines you intend to change. The face numbers them, and the header carries that window's `version`.
2. `edit` with `operation.type = "range"`, the same `X-Y`, and that `version` as `expected_version`.
3. For a change elsewhere in the file, use `search_replace` with no version. A miss says where a change already landed (`already present at line N`) or shows the closest numbered lines, so you correct the search without reading the file again.

Short form: **read the window -> range-edit that window -> search/replace elsewhere without a version**.

When a range edit reports that its window changed, read that range again and
retry with the fresh token.

## Sessions

```nu
# Continue session
"continue" | agent --session "session-id"
```

Every terminal run owns a session. A TUI or TTY run that names no `--session`
creates one at startup, so each turn is written to the store and the session is
listed by the switcher on the next launch. Only a headless A2A run stays
session-less until a caller's context or `--session` names one.

### Session storage

A session's conversation lives in the session store. The `--store` flag picks
the backend:

| `--store` | Where the session lives |
|-----------|--------------------------|
| `sqlite` (default) | `{cache}/{APP_DIR_NAME}/sessions.db` — one database holds every session |
| `memory` | An in-memory database. Nothing survives the process, so it fits one-off runs where nothing may persist |

`APP_DIR_NAME` is `nu-agent-dev` in debug builds and `nu-agent` in release
builds. One backend writes the store: SQLite, in a file or in memory. Pointing
an unsupported store name yields an `Invalid --store value` error.

**A stopped or failed turn keeps its completed work.** A turn is saved only
when it succeeds, so the host appends the interrupted turn's delta to the
session log itself: the prompt, the tool exchanges that finished (with their
real results), and the assistant text the turn streamed. A call killed
mid-execution is closed as `[interrupted]`, so the log stays valid. The next
turn continues from that log. A call the stop denied before it ran renders as a
not-run (⊘) tool block with the args preview of what would have run under it,
live and after a reload. No reason text renders. The batch's later calls the
stop skipped without dispatching render the same ⊘ shape. A `nu` command the
wall clock kills (`timeout_seconds` elapsed) or the turn's cancel stops renders
that same ⊘ block with the command preview, live and after a reload; the model
still receives the timeout or cancel as an error.

The status of every call is stored with the session, as a variant: success,
failure, or cancelled (the one class every non-completed call falls in). A
reloaded row renders the status the store holds, not one re-read from the
result text, so the timeout, the user's cancel, and a call the stop never
dispatched all rehydrate as the same ⊘ block. Sessions saved before the status
was stored keep the verdict their `is_error` flag carries — a failed call
renders ✕, a successful one ✓. A session saved before the error classification
was stored replays the kind its disposition falls back to and states no sentence
of its own.

**Resuming replays the session.** Attaching to a session projects its stored
messages onto the same event log a live turn produces and folds them through
the same reducer. The transcript rows, the tool statuses and their displays,
the usage counters, and the compaction bookkeeping are therefore the state the
live session ended in — a resumed session and a running one cannot disagree.
The stored messages, not the rendered rows, are the source: the transcript is
rebuilt, never re-parsed. A stored role outside the known set carries no
transcript row and is skipped.

**A warning appears when the turn's work could not be saved.** If another
writer moved the session log while the turn ran, the host leaves the log alone
and shows *"Turn stopped: the session log moved mid-turn; this turn's work was
not saved"* instead of writing a delta it cannot attribute.

**Stopping may take up to ~2 s.** After a cancel, the turn keeps draining the
model stream for a bounded grace so in-flight tools finish and their results
reach the session log.

**Re-login when the Copilot credentials do not load.** A stored Copilot login lives only in `copilot.json` in the Copilot credential directory. A login
stored anywhere else is not picked up; run `agent provider auth login
github-copilot` again.

### Session metadata

The host writes the session's state records itself:

- `rig::model` — the `provider/model` string the turn ran, taken from the
  resolved config rather than the wire descriptor (a custom provider on an
  OpenAI-shaped wire would otherwise be mislabelled).
- `rig::title` — the start of the session's **first** user message, so a resumed
  session keeps its original title.
- `meta.json` — the listing: title, labels, `updated`, model, message count, and
  plugins' listed values.

A model switch rewrites the model record and relists; it passes no title, so the
title is preserved.

`agent session list` and `agent session inspect` read these records. The plugin
command shows all seven listing fields (`id`, `title`, `model`, `messages`,
`updated`, `labels`, `listed` — `listed` as JSON text). The CLI's `agent session
list` table shows five of them (`ID`, `TITLE`, `MODEL`, `MESSAGES`, `UPDATED`):
`labels` and `listed` are plugin-owned metadata, so the CLI table leaves them
out. Use the plugin command when you need them.

A session whose store cannot be opened is skipped with a warning, so one
unreadable log does not hide the others.

### Open-store bound

A session's store is opened on first use and kept. At most **32** stores stay
open at once; the oldest is dropped when the bound is reached. A turn that still
holds the store keeps it alive through its `Arc`, and the next access reopens it.

On the `memory` backend nothing persists across opens, so an evicted session
disappears from `agent session list` entirely — its conversation lived only in
the store that was dropped.

### Compaction triggers and persistence

- Auto compaction fires when the next request would exceed the model's input limit less `reserve_tokens`: 16384 tokens (unset) or the count you set. The estimate counts the conversation's messages, the session preamble, and the tool definitions the request carries.
- A request the provider refuses as too long compacts without waiting for the threshold, and the turn recovers in that same turn: the summary lands and the request goes out again over the compacted context.
- Manual slash trigger:
  - `/compact` triggers force compaction immediately (bypasses the threshold gate)
  - a session that ends in its most recent compaction has nothing left to cut: `/compact` answers a warning saying so, publishes no completion block, and the inline suggestion row carries that reason instead of the command's summary — a turn after the compaction makes the command available again
  - `/uncompact` restores what the most recent compaction replaced (with nothing to undo it warns and changes nothing)
  - `/compact <args>` is treated as unknown for now
  - unknown slash commands emit a warning and processing continues
- Slash command text is runtime control input and is not forwarded as prompt text to the LLM.
- Manual and auto trigger sources share one execution path, and compaction persistence is durable:
  - the splice is written to the session's saved memory
  - the compacted message set is what the next run loads
  - transcript-visible compaction summary artifact includes source + summarized counts
  - compaction summary artifact includes summary preview/body from the produced summary text
  - the real token count resets after a compaction, so the next turn estimates from the summary until its first completion reports a counted total

### Compaction settings

The `[compaction]` block has three keys. Every key is optional: a key left out keeps the built-in default.

| key | type | meaning | unset |
|---|---|---|---|
| `enabled` | bool | whether a conversation is compacted on its own: near the window, and after a request refused as too long; `/compact` works either way | built-in default: `true` |
| `reserve_tokens` | int | tokens of the model's input limit kept free below the trigger | built-in default: `16384` |
| `keep_recent_tokens` | int | about how many tokens of the newest messages stay as they are; the older ones become the summary | built-in default: `20000` |

The behavior those keys shape:

- The newest messages stay as they are within the keep budget; the older ones become the summary.
- A short conversation is still summarized when `/compact` asks for it.
- A second compaction updates the previous summary rather than replacing it with an unrelated one.
- The summary request keeps your own text whole, keeps the beginning and the end of an over-long tool result, carries the session preamble as a labeled section, and lists the files the session read and edited.
- The summary records what became of the work — whether changes are uncommitted, committed, or pushed — carries only the questions that are still open, lets newer messages outrank the previous summary, and never mentions the compaction.
- A transient stream failure retries the summarizer call once before the compaction fails.

The block reference lives in [Configuration](@/docs/user/configuration.md#compaction).

CLI flags override config.toml, which overrides built-in defaults.

### Inline slash suggestions and slash commands

- Inline slash suggestions open immediately when input starts with `/`.
- Suggestions are non-modal and independent of command palette popup/table/state.
- Filtering is deterministic and incremental as input grows (`/c`, `/co`, ...).
- If slash prefix is removed, inline suggestions close cleanly and never fallback to command palette.
- `Up` and `BackTab` move the suggestion highlight up, and `Down` moves it down.
- `Tab` and `Enter` both accept the highlighted suggestion and submit it; the accepted command is not echoed into the transcript.
- Commands a loaded plugin declared are offered beside the built-in ones, under the same `/` label. A plugin row reads `/name — <description>`, with the description the manifest declares beside the label; a row wider than the popup is cut with an ellipsis and never wrapped. Accepting a plugin command fills the input with `/name ` and submits nothing: write the arguments after it, then press `Enter`. A submission whose first word names a plugin command runs as a turn, so the user row appears in the transcript; any other unmatched `/` text is dropped with a warning.
- `Esc` closes the suggestion list.
- Supported slash commands, each with the bucket the tty loop serves it in:
  - `/compact` — dispatch
  - `/uncompact` — dispatch
  - `/mcp` — panel
  - `/help` — panel
  - `/status` — panel
  - `/skills` — panel
  - `/models` — open picker
  - `/agent` — open picker
  - `/new` — dispatch
  - `/session` — open picker, and `/session <id>` switches to that session in place
  - `/theme` — open picker
  - `/stats` — stats toggle
  - `/plugins` — panel
  - `/tools` — panel
  - any command a loaded plugin declares, as `/<name>` — turn
- The tty loop serves each of those in exactly one bucket: a dispatch reaches the worker through the command router, a panel reads the runtime's own cells and paints them in the composer's place, an open picker opens the loop's picker over the pool the command names, a panel is the loop's own rows, the stats toggle flips the band under the status line, and a plugin command becomes a turn.
- `/help`, `/status`, `/mcp`, `/skills`, and `/plugins` route to the same action handlers as Ctrl-P entries. In the tty loop each one opens its panel in the composer's place: the panel's title with its controls line, its column names, one row per entry with the highlighted one marked, and the highlighted entry's details — see [Slash commands in the TTY loop](#slash-commands-in-the-tty-loop).
- `/models` and Ctrl-P `Models` route to the same shared model-picker action handler.
- `/stats` toggles the render-stats band: it sits under the status line at the screen bottom, two rows tall — a data row of counters plus a legend row decoding them — never covers the input box, the status line, or the transcript, and only `/stats` turns it on or off.
- `/new` clears the transcript, starts a new session, and shows the startup logo.
- `/new` and a session switch both settle the display the session that left was showing: the status line, an open permission card, the compaction display, and a stranded busy phase do not cross the boundary into the session that arrives. A turn still running keeps its own display.
- While a turn runs, `/new`, a model switch, and an agent switch apply when that turn finishes, and the status bar says so when the command arrives.
- A warning is transient footer state: it marks the status bar while it shows and never becomes a transcript row, so a resumed session replays no warning.
- A persisted system line replays as one transcript notice row, drawn in the system lane: transcript content is the only thing a resumed session replays.
- Unknown slash commands emit deterministic warning text and the interactive loop continues.
- A plugin command resolves at submit: the session submits the command's own instruction, followed by the arguments typed after the label, as the turn's prompt.
- Immediate slash command text is not echoed into the transcript and is not persisted as a session turn message.
- Compaction result artifacts remain transcript-visible (for example, compaction summary/source/count rows).
- Input soft-wraps at word boundaries; the input box grows up to 6 rows, then scrolls internally keeping the caret visible.
- The input caret is a buffer cell, not the terminal cursor. Insert mode paints a `▏` bar in the input text style; normal/visual mode reverses the character under the caret. The terminal cursor stays hidden, so the caret does not flicker when the pane repaints.
- A modifier+letter key with no binding never inserts text: `Ctrl`/`Alt`/`Super`+letter (for example `Ctrl-F`, `Alt-B`) leaves the input unchanged, while `Shift`+letter still types the capital and the bound `Ctrl` letters (`Ctrl-C`, `Ctrl-U`, `Ctrl-D`, `Ctrl-P`, `Ctrl-N`, `Ctrl-J`, `Ctrl-K`) keep their actions.

### Slash commands in the TTY loop

A `tty` run with no prompt and a terminal hosts the prompt loop. Its input starts a command palette on the first `/`, and every character typed after it narrows the list. `Up`/`Down` move the highlight, `Enter` or `Tab` confirms, and `Esc` closes the palette and drops the draft.

- `Ctrl-P` opens the launcher: the palette's action rows `Help`, `Status`, `MCPs`, `Skills`, `Plugins`, `Models`, `Agents`, `Sessions`, and `Theme`, drawn as the TUI's palette table — the column names `Action` and `Summary`, and one row per action, the highlighted one wearing `❯`, with the action's label in the first column and its sentence in the second. A typed letter narrows the rows and `Up`/`Down` (`Ctrl-P`/`Ctrl-N`) move the highlight. `Enter` or `Tab` hands the action to the same handler the matching slash command reaches: `Help`, `Status`, `MCPs`, `Skills`, and `Plugins` open their panel, and `Models`, `Agents`, `Sessions`, and `Theme` open their picker. `Esc` closes the launcher and gives the draft back untouched — the launcher's query is its own, so `/` stays the slash palette's trigger and the two entries remain distinct surfaces.

- `/models`, `/agent`, `/session`, and `/theme` open their picker, and the confirmed row switches the model, the persona, the session, or the theme.
- Typing the argument with the command keeps it: `/session <id>` submits as a switch to that session and paints that session's transcript, or `[session] attached nothing: <reason>` when nothing attaches. No picker opens and the argument is not dropped.
- A confirmed row that applied paints no row of its own: the status line under the composer names the model, the persona, and the session the surface runs as, so the applied switch is read there, and an applied theme's confirmation is the new colors themselves. A switch that applied nothing names the reason — `[model] switched nothing: <reason>`, `[agent] switched nothing: <reason>`, `[session] attached nothing: <reason>`, or `[theme] switched nothing: <reason>` — so the confirmed pick never clears the line in silence.
- A session switch paints the attached session's transcript, so the terminal shows the history the next prompt joins. The rows already printed above that block stay in scrollback: the loop erases the live block it owns, never the terminal's history.
- A theme switch applies the theme the confirmed picker row names: the preference is stored in the theme file (mode 0600) in its canonical kebab-case spelling, every frame folded after it is drawn in the new theme, and the loop's own rows repaint in it. A theme whose preference does not save is not applied, and `[theme] switched nothing: <reason>` says why.
- `/mcp` opens the MCPs panel in the composer's place and keeps it until `Esc`: the head `MCPs (↑/↓ select · type to filter · Enter/Space toggle · Esc close)`, the column names `Name | Visible tools | Status`, and one row per server — its name, the tools it makes visible to the model, and the icon its state settles as (`🟢` enabled, `🟡` connecting, `⚪` disabled, `🔴` failed) — then a blank row and the highlighted server's details. The highlighted row wears `❯`. `Up`/`Down` move the highlight and clamp at both ends, and the details follow it. A typed letter narrows the rows and the head becomes `Query: <text>`; `Backspace` widens them again. `Enter` or `Space` toggles the highlighted server through the runtime: an enabled or failed server is asked off, a disabled one is asked on, and the refreshed table paints the new icon, its tool count, and its details. A connecting server holds no runtime state yet, so the key does nothing until its connect answers. A toggle the runtime refuses paints its reason as a row and leaves the panel open. A server's details are `Server: <name> (<enabled|connecting|disabled|failed>)`, `Error: <reason>` or `Error: None`, and `Tools: a, b, c` with the callable names sorted, or `Tools: None`; a tool list longer than the details pane holds ends with the deterministic cue `+N more`, and a failure reason longer than the details rows hold ends with `… full reason in the log` under the reason's head instead of a silent tail cut. A server's row and its counts settle while the panel is open: the connect that runs off the startup path lands its tools and its outcome there, with no key pressed.
- `/plugins` opens the Plugins panel in the composer's place: the head `Plugins (↑/↓ select · type to filter · Esc close)`, the column names `Name | Version | State`, and one row per plugin in load order. A plugin the host is still loading reads `—` in its version cell and `loading`, and keeps the plain row: it has no outcome yet. A plugin the host skipped reads `—` in its version cell and `skipped`, and its whole row is drawn in the error style. The highlighted row wears `❯`, and `Up`/`Down` and a typed filter move it over the rows exactly as they do in `/mcp`. The highlighted plugin's details follow under a blank row: `Plugin: <name> (<loading|loaded|skipped>)` and, for a plugin that runs, `Version:`, `Capabilities:`, `Tools:`, and `Commands:` — or, for one the host skipped, `Error: <reason>`. A declaration a plugin does not carry prints `—`. A `loading` row becomes its outcome while the panel is open: the load that runs off the startup path resolves each row from its own fact, with no key pressed, and the last resolution retires every `loading` row. `Enter` and `Space` do nothing: the table is read-only.
- `/skills`, `/help`, and `/status` open their panel in the composer's place and answer no key but `Esc`: the skills rows, the loop's own commands and keys, and the session's facts are a static body, so no filter, highlight, or action key moves them.
- A table is cut to the terminal: a paint width too narrow for the full table drops the middle column first, so the state column survives and no row is wider than the terminal.
- A panel is what the user is reading, so it takes the composer's place while it is open and the input frame is not painted: `Esc` closes the panel and the composer returns. The scroll keys a controls line names in the TUI are not bound here — a panel paints its whole body, and `Esc` gives the line back.
- `/stats` toggles the render-stats band: two rows under the status line at the screen's bottom, the counters on the first and the legend that decodes them on the second. The counters are the ones the loop holds — the newest call's total tokens, the model's context window, the session's spend, the prompts queued behind the turn, and the entries the running turn is still growing — and a counter the loop does not hold says `unreported`, `unknown`, or `unpriced`. A row narrower than its text drops leading segments and keeps the tail. No other command or key moves the band.
- Every other submission is answered rather than cleared: a `/` line that names no command, including one given an argument this loop applies nowhere, prints `Unknown slash command: <text>` above the prompt line, the words the stage refuses it with; a submission that is no slash command at all prints `<text> is not run by this surface`.

Every picker and every info panel draws the TUI's table as plain text in the prompt frame's place: the frame is not painted while one of them is open — the slash palette, the launcher, each picker and the level popup, the permission card, and every panel take the place the composer would — and it returns exactly when the last of them closes. One row per option grows downward from the top, no row wider than the terminal. `/stats` is the one surface that is no overlay: its band toggles beside the composer and never covers the input, so the frame stays.

The picker opens on a `Query: <text>` line instead of a title naming the pool, so the block says what the query selects. The slash palette's query is the draft the user typed, without the leading `/`; every other picker keeps its own query, and the theme picker shows the sentence `Select a color theme` under the query line.

- The model picker draws the columns `MODEL`, `CTX`, and `PRICE`, then one cell per marker. A row is the model identity indented one step, the context window in thousands, the price as `$in/$out` per million tokens, `*` when the session runs that model, and `◆` when the configuration declares it. One head row opens every contiguous run of one provider and carries that provider's display name. A model that the session's newest call no longer fits is dimmed; the active model never dims. The selected row's identity is repeated under the table.
- The agent picker draws the columns `Agent`, `Description`, and `A`, with `*` in `A` for the persona the session runs as. The selected row's name and description are repeated under the table as `<name> — <description>`, or as the name alone when the persona carries no description.
- The session picker groups its rows by day under one head each: `Today`, `Yesterday`, or the day's date (`Sep 30`, and `Sep 30, 2024` for an earlier year). Each row is the stored title, indented one step under its head, and a session with no stored title draws an empty row. Sessions are listed most recent first, and sessions with no recorded time come last.
- The theme picker shows the sentence `Select a color theme` above a single `Theme` column, and each row is the theme's display name. The row confirms the theme's canonical name, which is the value the preference file stores.
- The reasoning-level popup opens from a model that lists levels. It shows a single `Level` column, with `Default` first and then the levels the model lists. `Default` switches to `provider/model`; a level switches to `provider/model#<level>`.
- A picker with no row to show says so in its own words instead of drawing an empty block: the model, agent, session, and theme pickers and the level popup each name their own reason.
- In the level step, `Esc` returns to the model list with the selection kept. `Esc` in any other picker closes it and drops the draft — the palette's rule above applies to the palette alone. `Esc` closes an open panel and the composer returns. `Ctrl-C` closes an open picker or panel without arming the quit confirmation.

### Prompt queue and cancel-on-empty-Enter

- Submitting a prompt while a turn is busy queues it; the queued prompts run after the active turn completes.
- Typing while a turn is busy edits the draft: characters, `Backspace`, `Delete`, and `Alt-Enter`/`Shift-Enter` newlines reach the input box, and `Enter` queues the prompt instead of dropping it. A bracketed paste while a turn is busy is still dropped.
- Queued prompts render as one merged user-message block stacked directly above the input box: a tinted padding line above and below the text, a continuous `╎` gutter down every row with no separators between messages, and one blank row separating the block from the transcript. Text wraps at the transcript user-message width, so the stack's rail and text columns match the transcript user rows.
- The queue drains as one submission, and that submitted block renders the same one-row-per-message rhythm as the stack — no blank line between the coalesced prompts.
- Pressing Enter on empty input while a turn is busy and at least one prompt is queued cancels the active turn. The queued prompts then run through the normal drain path.
- Pressing Enter on empty input while idle, or while busy with no queued prompts, does nothing.
- Stopping a turn shows `Turn stopped` in the status bar until the next turn starts or the surface moves to another session, and keeps the turn's completed work in the session.
- `Esc` while a turn runs first folds an expanded thinking rail back to its one-liner — one rail per press, most recent first — and only a press with no expanded rail reaches the cancel gesture: it arms the cancel confirmation (`Esc again to cancel`), and a second `Esc` cancels the turn. While a picker or an info panel is open, `Esc` closes it and does nothing else: the next bare `Esc` arms the confirmation. The arm lives exactly as long as its message — once the message expires, the next `Esc` sweeps the expired arm and, with a rail still expanded, folds that rail instead of re-arming. A confirmed cancel shows `Cancelling…` in the status bar; the turn end clears it. The marker is an ordinary status message, so it expires after 5 seconds: a cancel still running after that leaves the status bar empty until the turn ends.
- If the turn finishes between the two presses, the next `Esc` shows `turn already finished — nothing to cancel` instead of silently toggling the input mode. The notice appears once and expires through its own TTL.

### Ctrl-C quit guard

- `Ctrl-C` is intercepted globally, before any popup or mode routing. Each press does exactly one thing.
- A permission card open: `Ctrl-C` answers the ask with `deny` and closes the card, exactly as the TTY loop does — a cancel's disposition is the timeout's, so no cancel lands as a grant. The session keeps running: the press does not arm or quit. `d` is the plain deny key; with a card up, `Esc` behaves as usual (mode exit; an expanded thinking rail folds first; otherwise it arms the turn-cancel confirmation). A confirmed cancel auto-denies the pending request and closes the card.
- Any other popup open (picker, info panel, inline slash): `Ctrl-C` closes it without arming and without changing the draft.
- No popup and a non-empty draft: `Ctrl-C` clears the draft without arming. The turn state is unchanged, so a busy turn keeps running.
- No popup and an empty draft: `Ctrl-C` arms the quit confirmation. On an idle session a centered danger-styled confirm card opens, with the keys legend `Enter/y quit · Esc/n cancel` on its hint row and `Quit the session?` beneath it; on a busy turn the status bar shows `Ctrl-C again to quit` and no card paints.
- While the card is up, `y` or `Enter` confirms the quit and `Esc` or `n` dismisses it without quitting (`Esc` ends at the card and does not exit insert mode). Any other key disarms the card and routes normally. When the arm runs out the card closes, and the next `Ctrl-C` re-opens it instead of quitting.
- A second `Ctrl-C` within 5 seconds quits. While a turn is busy, quitting also requests cancel.
- Any other key or a paste disarms the confirmation. A resize leaves it armed.
- The confirmation expires after 5 seconds; the status message expires through its own 5 second TTL.

### Model picker and switch semantics

- `/models` opens an inline model picker in TUI.
- Ctrl-P `Models` opens the same picker path (launcher parity with slash).
- Confirming a model whose cache row lists reasoning levels opens a second popup: `Default` first, then the model's listed levels, `none` included where the row lists it. `Default` switches to `provider/model`, a level to `provider/model#<word>`, and `#none` turns reasoning off. `Esc` returns to the model list with the selection kept; a model with no listed levels switches straight away.
- Model switch resolution uses cached startup `PluginConfig` for session lifetime (no plugin-config re-read per switch).
- Successful switch applies full resolved model configuration for next turn execution.
- Footer/status active model identity updates immediately after successful switch, including any level suffix.

### Consolidated modal system

- Modal layout uses one policy source keyed by panel kind.
- A popup's height is measured from its content rows plus the frame, hint, and footer rows it owns, clamped to its kind's minimum and maximum and to the screen; a surface with few rows is only as tall as it needs, and a long list stops at the cap and scrolls inside it.
- A picker's navigation keys ride the hint row inside the popup, ahead of the query line, so the title carries only the panel label and the keys never clip with it.
- Popup content keeps one blank column between itself and the border on each side, so text and tables never touch the frame; the title stays on the border row.
- Help modal uses larger readable viewport.
- Status modal uses compact content-fit viewport.
- MCP/Skills/Plugins/Models use balanced default modal layout.
- The Status panel is a two-column list: the labels (`Agent`, `Model`, `MCP`, `LLM-visible MCP tools`, `Failures`, `Log`) share one label column in the meta ink, the model's `(idle)`/`(busy)` phase word sits beside the `Model` label, and each value paints in the text ink with its muted details (`configured=` and friends, a failure's reason) in the meta ink. A value wider than its column wraps with its continuation rows indented to the value column and is never ellipsized; each failed MCP server takes its own row.
- Modal containers use rounded borders with dimmed backdrop while modal/picker is open.
- The Help, Status, and Skills panels carry their scroll position on a row inside the popup, and a vertical scrollbar on the body's right edge while their content overflows; the bar is absent when the content fits. It is the transcript pane's bar: a `┃` thumb in the focus ink on a `║` rail in the meta ink, riding the track from top to bottom as the panel scrolls.
- Each Skills panel item is its own block: the name in the emphasis ink, the `(source)` tag in the meta ink, the ` — description` tail in the tool-meta ink, and one blank row between consecutive items.

### MCP panel error presentation

- MCP table stays compact: `Name`, `Visible tools`, `Status`.
- `Status` is iconized with UTF-8 emoji for quick scan: `🟢` enabled, `⚪` disabled, `🔴` failed.
- `Visible tools` is derived from live LLM-visible MCP tool mapping per server (not gated by row state text).
- Full error text is shown below the table for the currently selected MCP row.
- Selected-row details include compact `Tools: a, b, c` formatting with sorted visible tool names; fallback is `Tools: None`.
- MCP layout keeps table as primary pane in typical modal heights; details stay compact.
- When tool names exceed the details line budget, tools remain comma-separated and end with deterministic truncation cue: `+N more`.
- If selected row has no error reason, details pane shows `Error: None`.
- Keyboard selection behavior is unchanged; moving selection updates the details pane.
- The controls line is `↑/↓ select · type to filter · Enter/Space toggle · Esc close`; the top legend line is removed.
- The tty loop prints the same facts as text from the same cells: the table with its icons and the first row's details, in the same words (`Error: None`, `Tools: None`, `+N more`) — see [Slash commands in the TTY loop](#slash-commands-in-the-tty-loop).

### Plugins panel

- The panel is read-only: it lists every plugin the host reported, in declaration order.
- Each row shows the plugin's name, its version, and whether the host loaded, skipped, or is still loading it. The capabilities, tools and commands the plugin declares belong to the details pane, not the row.
- The plugins the session's directory declares, and the load has not resolved yet, show a `loading` row: `—` in the version cell, no declaration, and the plain row style. Each one resolves from its own fact as the background load lands, and the last resolution retires every remaining `loading` row.
- A plugin the host skipped carries no declaration: its version cell shows `—`, its state cell reads `skipped`, and the row is drawn in the error style. There are no capability, tool-count or command cells.
- The details pane follows the selected row: a running plugin shows its version, capabilities, tools, and commands; a skipped plugin shows the error that stopped it.
- The pane wraps a long row to its width and cuts the stack head-first at its height, so the identity row and the reason always survive.
- Type to filter the rows, `Up`/`Down` (`Ctrl-P`/`Ctrl-K`, `Ctrl-N`/`Ctrl-J`) to move, `PgUp`/`PgDn` to page, `Backspace` to widen, `Esc` to clear the query and close.
- The tty loop prints the same table as text from the same cells, with the first row's details and the same `—` cells and error style — see [Slash commands in the TTY loop](#slash-commands-in-the-tty-loop).

## Permission-based tool visibility

Permissions control both **visibility** and **authorization**. A tool is hidden
from the LLM when the run could not authorise a call to it: `deny` rules always
hide, and an `ask` rule hides wherever no one can answer a card. Headless is that
surface — the A2A standing log has no one to ask — so it offers `allow` rules
alone.

| Action | TUI / TTY / plugin / ACP | Headless | Behavior |
|--------|--------------------------|----------|----------|
| `allow` | visible | visible | Runs without prompting |
| `ask` | visible | **hidden** | TUI/TTY: user prompted before each use. Headless: not offered, because a call it could not authorise would only spend a turn to be denied |
| `deny` (tool-level) | **hidden** | **hidden** | Hidden from the LLM tool list |
| `deny` (granular, e.g. `nu.command`) | visible | follows the tool's own rule | Tool visible; specific commands blocked at runtime |

### Defaults

| Mode | Default when no `permissions` configured |
|------|------------------------------------------|
| TUI (interactive) | `"*": "ask"` — all tools visible, user prompted |
| TTY (non-interactive) | `"*": "deny"` — only explicit `allow` rules and `ask` tools are offered |
| Headless (`agent a2a --mode headless`) | `"*": "deny"` — only explicit `allow` rules are offered |

The shipped defaults also carry explicit rules: `read`, `glob`, `grep`, `ast` and
`c5t_*` are allowed, and `nu` asks. So `nu` is the one shipped tool an
interactive run offers and a headless run does not.

### TTY allowlist example

In non-interactive (TTY/pipe) mode, deny everything by default and allow only
the tools you need:

```toml
[permissions]
"*" = "deny"
read = "allow"
grep = "allow"
glob = "allow"
"c5t_get*" = "allow"
"c5t_list*" = "allow"
```

### TUI denylist example

In interactive (TUI) mode, ask for everything by default and deny tools that
should never be available:

```toml
[permissions]
"*" = "ask"
"nu" = "deny"
edit = "deny"
```

## Flag reference

`agent` (TUI unless `--mode` names another mode):

- `--mode <tui|tty|headless>` — execution mode; resolved `--mode` > `AGENT_MODE` > the `mode` key of `config.toml` > `tui` (see [Modes](#modes))
- `--model <provider/model>` / `-m` — model to use in `provider/model` format
- `--api-key <string>` — API key override for the provider
- `--base-url <string>` — custom API endpoint URL
- `--temperature <number>` — sampling temperature (0.0 to 2.0)
- `--max-context-tokens <int>` — maximum context window size (input + output)
- `--max-output-tokens <int>` — maximum output tokens
- `--max-turns <int>` — maximum tool calling turns
- `--on-prompt-budget-tokens <int>` — token budget the plugins' `on_prompt` augmentation may fill (default: 4096; see [Plugins](@/docs/user/plugins.md))
- `--tools <record>` — record of tool closures `{name: closure, ...}`
- `--permissions <record>` — structured permissions overlay for this run
- `--tool-timeout <duration>` / `-t` — tool execution timeout (default: 30s)
- `--session <id>` — session ID to resume (auto-creates if missing)
- `--repetition-guard <string>` — enable or disable the repetition guard (`on|off`); unset keeps the configured value (enabled by default)
- `--verbose` / `-v` — increase UX detail; repeat (`-v`, `-vv`, `-vvv`). In headless it climbs the log's tier: `-v` adds the tool call summaries and the per-turn token total, `-vv` adds the result and preview bodies
- `--quiet` / `-q` — suppress non-essential UX progress output
- `--log-format <string>` — headless log format: `text` (the painted rows) or `json` (one object per line); defaults to `json` in `headless` and `text` in every other mode. The flag serves the headless log only: `--mode tty` refuses a run that carries it
- `--log-level <string>` — file log level (`error|warn|info|debug|trace`); writes to this instance's file in `{state base}/nu-agent/logs/` (see [Log file](#log-file)); in `headless` it is also the flag that turns that file on
- `--agent <name>` — load an agent persona from `.agents/<name>.md`
- `--name <string>` — agent instance identity for multi-agent messaging
- `--parent-name <string>` — parent agent name for sub-agent reporting (internal)
- `--store <string>` — session store backend: `sqlite|memory`
- `--theme <name>` — TUI theme: `catppuccin-mocha` (default), `catppuccin-latte`,
  `catppuccin-frappe`, `catppuccin-macchiato`, `nord`, `gruvbox-dark`,
  `gruvbox-light`, `solarized-dark`, `solarized-light`, `tokyo-night`,
  `tokyo-night-storm`, `tokyo-night-day`, `dracula`, `one-dark`, or `one-light`.
  Resolved `--theme` > `theme` in `config.toml` > the saved picker preference >
  `catppuccin-mocha`; an unknown value is an error (see
  [Theme](@/docs/user/configuration.md#theme))
- `--clipboard <auto|native|osc52>` — clipboard backend a copy writes through:
  `auto` (default), `native`, or `osc52`. Resolved `--clipboard` >
  `clipboard_mode` in `config.toml` > `auto`; an unknown value is an error (see
  [Clipboard](@/docs/user/configuration.md#clipboard))

## Log file

The agent logs to a file only; it never writes log output to the terminal.

- The target is this instance's own file in `{state base}/nu-agent/logs/` — `$XDG_STATE_HOME/nu-agent/logs/` by default, and `nu-agent-dev` instead of `nu-agent` in a debug build. See [Paths](@/docs/user/configuration.md#paths) for the full ladder.
- The file name names the instance: `agent-{name}-{pid}.log`, and `agent-{pid}.log` without a name. `{name}` is the `--name` value. The pid is always part of the name, so two same-named instances never interleave into one file. A name becomes a file name part, so characters outside `A-Z a-z 0-9 . _ -` become `-`.
- The role is recorded in the file's header lines, never in its file name: `tui` for the default route (TUI, TTY, and single-prompt runs), `a2a` for the A2A server, `acp` for the ACP server, and `run` for the one-shot subcommands and the plugin's pipeline runs. The header also carries the name when the run has one, the pid, and the RFC 3339 start time.
- The TUI shows the full path of its own instance file in the Status panel (`/status`), as the value of its `Log` row; a path wider than the value column wraps across rows at the value column instead of being cut. That path is the file the run writes, so no directory listing is needed to find it.
- `NU_AGENT_STATE_HOME` applies from process start: the environment is readable before `config.toml` loads, so the log directory is correct from the first line, with no re-initialization.
- A `[paths].state_home` value in `config.toml` applies only after the config file is loaded: the sink swaps to `{value}/nu-agent/logs/` at that point and keeps the instance's own file name.
- In the pre-load window — the first few startup lines — the log goes to the derived default, i.e. `$XDG_STATE_HOME`'s tree or `~/.local/state`.
- Every route writes the file without a flag, with one exception: `agent a2a --mode headless` opens none. A deployed worker's evidence is its JSON log stream and its readiness probe, so an opted-out headless run drops `log` records: no file, no ring, and the default panic hook, whose message reaches stderr. An explicit `--log-level` opts the run back in, `off` included (a silenced file still names the instance). `RUST_LOG` alone does not: an ambient value in a manifest never makes a container write a file.
- `RUST_LOG` and `--log-level` set the filter; the default is `info`. `warn` and above always reaches the file, whatever the filter asks for.
- Each instance keeps its own file, appended run after run. A second instance starting never rotates, truncates, or collects the file another instance is writing.
- At open the store keeps the newest 20 instance files. Three files are never collected: the opening instance's own file, a file modified within the last hour, and a file the platform refuses to remove. A writer that froze still leaves a recent trail, so that trail survives.
- When the state ladder does not resolve or the instance's file cannot open, the log goes to `{temp dir}/nu-agent-log-{pid}.log` with the reason as its first line, and the run continues.
- Each line reaches the file once, as it is written. On quit and on a panic, the last 500 lines are appended as a `ring dump` block only when the file does not already hold them: an `--log-level off` run, or a run whose file could not be opened or written. An audible run appends nothing, so its file carries each line once.

## Subcommands

```nu
# Configuration
agent config init [--force]

# Model discovery
agent models sync
agent models list [--provider <name>]

# Provider auth (OS keychain)
agent provider auth login <name> [--api-key <key>]
agent provider auth logout <name>
agent provider auth status

# MCP auth
agent mcp auth login <server>
agent mcp auth logout <server>
agent mcp auth status

# Sessions
agent session list [--store <type>]
agent session clear <id> [--store <type>]
agent session inspect <id> [--store <type>]

# A2A mesh peer (--agent is required)
agent a2a --agent <name> [--port <port>] [--mesh-key <key>] [--mode <tui|headless>]
```

### Provider auth (OS keychain)

Provider credentials live in the OS keychain, and the startup probe that detects it is time-bounded. If the keychain service does not answer within 5 seconds, the agent stops waiting and reports the keychain backend as unavailable instead of blocking startup. The report names the escape: set `AGENT_VAULT_BACKEND=env` to read secrets from the environment, or `AGENT_VAULT_BACKEND=file` to use the plaintext file store.

### A2A serve

`agent a2a` serves this agent on the mesh. A mesh peer must be launched with `--agent <name>`; without it the peer refuses to serve, because its identity, hook envelopes, facts, and agent card all stamp from the persona.

- `--mesh-key <string>` — mesh isolation key; agents only discover peers with the same key (default: SHA-256 of cwd)
- `--mode <tui|headless>` — `tui` (the default when nothing names a mode) serves the peer and paints the A2A lanes in the full-screen UI; `headless` serves the peer and paints them as the standing log, which is the container (Docker, k8s) form. The mode resolves the same way here: `--mode` > `AGENT_MODE` > the `mode` key of `config.toml` > `tui`

### A2A mesh details

A mesh key isolates one mesh from another: agents discover only peers that use
the same key. The key resolves in this order, highest first: `--mesh-key`,
`AGENT_MESH_KEY`, then a value derived from the working directory — the SHA-256
of the cwd, first 7 hex characters.

A peer client must spell the message role exactly `ROLE_USER` or `ROLE_AGENT`.
Any other spelling, lowercase `user` for example, fails deserialization: the
server answers HTTP 400 with `INVALID_ARGUMENT` and `Invalid request: malformed
'message'`. A message must also carry a non-empty `parts` list.

A peer task that reaches a terminal state shows up as one user row in the
transcript: `[A2A] Task {id-8chars} by {peer label}: {STATE}.` The id is the
first 8 characters of the task id, the peer label is the local label of the peer
the task went to, and the state is uppercase with no `TASK_STATE_` prefix, such
as `COMPLETED`, `FAILED`, or `CANCELED`. The full task record — history and
artifacts — stays in the model's context, not in the row.

An `agent a2a` session registers six peer tools for the model: `agent_list`,
`agent_getCard`, `tasks_send`, `tasks_get`, `tasks_cancel`, and `tasks_list`.

## MCP Authentication Commands

Manage OAuth credentials for MCP servers. These commands operate on the credential store (not config.toml).

### `agent mcp auth login`

Triggers the OAuth authorization-code flow with PKCE for a configured MCP server. Opens a browser to the server's authorization URL and waits for the callback.

```nu
agent mcp auth login my-server
```

The MCP server must be configured with `auth.type = "oauth"` in config.toml. On success, tokens are saved to the credential store and automatically refreshed on expiry.

Example output (stderr):

```
Opening browser to authenticate with MCP server 'my-server'...
If the browser doesn't open, visit:
  http://auth-server.example.com/authorize?response_type=code&client_id=...
Successfully authenticated with MCP server 'my-server'
```

#### What happens during login

The OAuth authorization-code flow with PKCE proceeds as follows:

1. **Load config** — reads the MCP server configuration from config.toml.
2. **Start callback server** — binds a local HTTP server to `127.0.0.1` on a random port to receive the OAuth redirect.
3. **Discover OAuth metadata** — fetches `/.well-known/oauth-authorization-server` from the server URL to find authorization, token, and registration endpoints.
4. **Register client** — if no `client-id` is configured, performs dynamic client registration via the discovered registration endpoint. If `client-id` is configured, uses it directly.
5. **Generate PKCE challenge** — creates a cryptographically random `code_verifier` and `code_challenge` (SHA-256 hashed) for the authorization request.
6. **Build authorization URL** — constructs the URL with `response_type=code`, `client_id`, `redirect_uri`, `scope`, `state` (CSRF token), and `code_challenge`.
7. **Open browser** — launches the system browser to the authorization URL.
8. **User authenticates** — the user logs in and grants consent in the browser.
9. **Browser redirects** — the authorization server redirects to the callback server at `http://127.0.0.1:<random-port>/mcp/oauth/callback?code=...&state=...`.
10. **Validate state** — the callback server verifies the `state` parameter matches the one sent (CSRF protection).
11. **Exchange code for tokens** — sends the authorization code, `code_verifier`, and `redirect_uri` to the token endpoint. Receives `access_token`, `refresh_token`, and `expires_in`.
12. **Save credentials** — stores the tokens in the OS keychain. When no keychain is available, the agent uses its file store instead.
13. **Stop callback server** — shuts down the local HTTP server.

On subsequent agent runs, the stored access token is used automatically. If expired, the refresh token is used to obtain a new access token without user interaction.

### `agent mcp auth logout`

Clears stored OAuth tokens and client registration data for a server. Does not modify config.toml.

```nu
agent mcp auth logout my-server
```

Example output:

```
Cleared credentials for 'my-server'
```

If no credentials are stored for the server:

```
No stored credentials for 'my-server'
```

### `agent mcp auth status`

Shows authentication status for all configured MCP servers as a table.

```nu
agent mcp auth status
```

Example output:

```
╭───────┬───────────┬──────────────────────────────────────────╮
│ server│ auth_type │ status                                   │
├───────┼───────────┼──────────────────────────────────────────┤
│ c5t   │ none      │ no auth required                         │
│ nu    │ bearer    │ static token (from config)                │
│ gh    │ oauth     │ authenticated (token valid)               │
│ gitlab│ oauth     │ authenticated (token expired — will       │
│       │           │ refresh)                                  │
│ jira  │ oauth     │ not authenticated (run: agent mcp auth    │
│       │           │ login jira)                                │
╰───────┴───────────┴──────────────────────────────────────────╯
```

Status values:

| Status | Meaning |
|--------|---------|
| `no auth required` | Server uses `auth: { type: "none" }` |
| `static token (from config)` | Server uses `auth: { type: "bearer" }` |
| `authenticated (token valid)` | OAuth token is stored and not expired |
| `authenticated (token expired — will refresh)` | OAuth token is expired; auto-refresh on next use |
| `not authenticated (run: ...)` | OAuth server with no stored credentials |

### Troubleshooting

| Symptom | Cause | Fix |
|---------|-------|-----|
| `401 Unauthorized` | Missing or invalid credentials | Run `agent mcp auth login <name>` |
| `403 Forbidden` | Insufficient OAuth scopes | Re-login with additional scopes in the `auth.scope` config field |
| `Callback port in use` | Another process is using the callback port. Stop it or configure a different `redirect-uri`. |
| `Token expired` | Refresh token also expired | Run `agent mcp auth login <name>` to re-authenticate |
| `OAuth requires HTTP or SSE transport` | OAuth configured on stdio server | Change transport to `sse` or `http` in config.toml |

## Output contract

- `stdout`: final machine-readable Nushell record output only.
- `stderr`: interactive UX/progress output (spinner while busy, tool progress, warnings, completion).

This keeps pipelines stable while preserving interactive feedback.

## TUI transcript markdown and fenced code

When running in TUI mode, assistant markdown is projected into transcript-friendly
lines. Each markdown element maps to a dedicated style. Colors are named; the
concrete RGB values come from the active theme (`--theme`, default
`catppuccin-mocha`).

| Element | Style |
|---------|-------|
| Heading level 1-6 | bold, one tone per level — the theme's heading slots (generic + levels 1-6) |
| Table header cells | bold, the generic heading tone |
| Table data cells | default text color |
| Bold / italic / bold italic | the emphasis tone, with the matching bold/italic modifier |
| Block quote text and `│` prefix | the quote tone |
| Link label | the link tone |
| Link URL suffix | the link_url tone, italic, underline |
| Inline code | the inline_code tone, no dim |
| List markers (`•`, `1.`) | the list_marker tone |
| Code keyword / type / function | the code_keyword / code_type / code_function tones |
| Code variable / constant | the code_variable / code_constant tones |
| Code string / number / operator | the code_string / code_number / code_operator tones |
| Code punctuation / comment | the code_punctuation / code_comment tones, the comment italic |

- Supported markdown constructs (for example headings, emphasis, lists,
  blockquotes, and code fences) are rendered with deterministic formatting.
- Fenced code blocks with recognized languages use token-level syntax styles in
  the transcript.
- Unknown or unsupported fence languages fall back to plain code rendering
  (stable, readable, and non-panicking).

The fallback behavior keeps transcript output predictable even when model output
contains malformed markdown or uncommon language identifiers.

In TTY mode the same elements are painted in the same slots: each SGR run selects
the theme's own truecolor foreground (`38;2;R;G;B`), so a palette change moves
both surfaces together. Only the attributes are fixed:

| Element | SGR attributes | Theme slot |
|---------|----------------|------------|
| Heading level 1-6 | `1` | the heading slot for that level |
| Bold / italic / bold italic | `1` / `3` / `1;3` | `markdown.emphasis` |
| Link label / URL suffix | none / `3;4` | `markdown.link` / `markdown.link_url` |
| Block quote | none | `markdown.quote` |
| Inline code | none | `markdown.inline_code` |
| List markers | none | `markdown.list_marker` |
| Code keyword / type / function | none | the matching markdown code slot |
| Code variable / constant | none | the matching markdown code slot |
| Code string / number / operator | none | the matching markdown code slot |
| Code punctuation / comment | none / `3` | the matching markdown code slot |

Every row also carries a background, so the terminal shows the pane the TUI
paints rather than its own default:

- `base` behind every row: the pane's own background.
- the user surface under a user turn — every row of it, the gutter included.
- the code surface under a banded code or diff body, with its diff lines taking
the add and remove tints over that surface.
- a row with no text paints nothing: there is no cell to tint.

The loop's own blocks paint through the same seam, in the TUI's named slots:

- the footer's indicator takes `running` while a turn runs and `success` when none
  does, the agent takes `assistant`, the `┃` separators take `separator`, the model
  and the usage tail take `muted`, and the branch takes `focus`;
- the palette's query line, its column names and its rows take `muted`, and its
  chosen row takes `focus`;
- the gate card's decision keys take `running`, and its question and preview
  `muted`;
- the banner takes `banner`, and the composer's prompt column takes `user_accent`;
- a gutter marker takes its lane's slot, and a status glyph takes the slot of the
  state it marks.

With color off — a pipe or a redirect — every escape is dropped, backgrounds
included, and the rows are their plain text.

### Examples

Pipeline-safe capture of final output:

```nu
let result = ("Summarize repo" | agent --quiet)
$result._meta.usage.total_tokens
```

Interactive debugging with detailed stderr UX:

```nu
"Investigate failures" | agent -vv
```

## Reasoning rail and inline thinking

When the active model reasons before it answers, the TUI shows what it is doing
without flooding the transcript:

- While a call thinks, one rail row spins: `Thinking`.
- When the call stops thinking, that row becomes a one-line summary with how long
  the call thought, for example `Thinking · ⏱ 1.2s`. A redacted block shows
  `Thinking · thinking withheld` instead of a duration.
- `Ctrl-t` expands the current thinking element in place: the full reasoning text
  opens under the one-liner and the transcript re-flows around it. Pressing
  `Ctrl-t` again closes it. With no thinking element yet, the key does nothing.
- With a turn running, `Esc` folds the most recent expanded rail back to its
  one-liner — one rail per press, most recent first — and only a press with no
  expanded rail moves on to the cancel gesture. A live cancel confirmation always
  wins: `Esc` on an armed confirmation cancels the turn instead of folding a rail.
- A left click on any thinking row toggles that one rail, so two rails keep their
  own state: opening one never closes another.
- A bare `t` is just text: it types into the prompt and never touches a rail.
- Selecting `#none` on the model turns reasoning off for that turn: the rail
  never appears, and the model never thinks.
- A retried call replaces its provisional reasoning, exactly as it replaces its
  provisional answer, so a retry leaves one settled row.
- A call still thinking when its turn fails settles its rail as cancelled instead
  of leaving the spinner running, and the next thinking call opens a fresh rail.
- A resumed session re-emits the rails the store kept, closed and without a
  duration (the store keeps no timing).

The TTY draws the same rail, one `✻` row per call: `Thinking` while the call
thinks, then the one-liner with the time the call thought. In the interactive
loop that rail is part of the live block, so the two keys above reach it there:
`Ctrl-t` expands the current rail in place and a busy `Esc` folds the most recent
expanded one. The TTY has one constraint the TUI does not: a row the terminal
already scrolled stays as printed, and the loop rewrites only the block it owns.
So the rail a key names is one the live block still holds — the call now thinking
— and a rail that already scrolled into the scrollback keeps its one-liner;
opening it would be a claim the surface cannot paint. When the wire reports a
reasoning-token count, both surfaces show it: the TUI status cells add it beside
the token totals and the TTY usage line appends it. A wire that reports no count
shows none, never a zero.

### Busy indicator behavior

- Busy state is shown via spinner on interactive TTY stderr.
- Default UX does **not** print redundant persistent busy lines like "thinking" or "response ready".
- Default tool lifecycle UX is concise and singular:
  - busy: `[spinner] tool <tool_name> args=<truncated_args>` while running
  - completion: `✓ tool <tool_name> args=<truncated_args>` or `✗ tool <tool_name> args=<truncated_args>` exactly once
  - result payload follows on next line(s) as a separate block when meaningful
- Concise levels print non-empty payloads verbatim (including `null`, `[]`, and `{}`).
- In non-interactive stderr (non-TTY), spinner is disabled and only policy-driven persistent lines are shown.

## Keyboard modes

The TUI has three keyboard modes: insert, normal, and visual. A run starts in
insert mode. The glyph at the left of the input box names the mode: `❯` is insert
mode, and `❮` is normal or visual mode. The caret follows the mode too: insert
mode paints a `▏` bar in the input text, and normal and visual mode reverse the
character under the caret.

`Ctrl-C` runs the quit guard in every mode (see [Ctrl-C quit guard](#ctrl-c-quit-guard)),
and `Ctrl-P` opens the command palette in normal and visual mode.

### Insert mode

Typing edits the prompt.

- `Enter` submits the prompt, or queues it while a turn runs. An empty `Enter`
  during a running turn cancels that turn, while the queue holds at least one
  prompt (see [Prompt queue and
  cancel-on-empty-Enter](#prompt-queue-and-cancel-on-empty-enter)).
- `Esc` leaves insert mode for normal mode. With a turn running, the press also
  runs the busy `Esc` behavior: it folds an expanded thinking rail, one rail per
  press, and a press with no expanded rail arms the turn-cancel confirmation.
- The `j` then `j` or `k` chord leaves insert mode for normal mode. The second
  key must follow within 500 ms, and the two characters never reach the draft.
- While a turn runs, the editing keys are dropped, so the running turn cannot
  take edits. The normal and visual keymaps stay reachable.
- `Tab` cycles the loaded agent personas, when a run has more than one.
- `Ctrl-t` expands or folds the current thinking rail (see [Reasoning rail and
  inline thinking](#reasoning-rail-and-inline-thinking)).

### Normal mode

Normal mode is the navigation keymap over the transcript, and entering it focuses
the transcript pane.

- `i` returns to insert mode.
- `v` enters visual mode at the transcript cursor. `v` needs the transcript pane
  focused: a press while the input pane is focused sets a status message and
  selects nothing.
- `j` and `k` scroll the transcript one row down and up. `PageDown`/`Ctrl-D` and
  `PageUp`/`Ctrl-U` scroll one page.
- `g` `g` jumps to the top of the transcript, and `G` to the bottom.
- `h`, `Tab`, `l`, and `Shift-Tab` move the pane focus between the transcript and
  the input box.
- `Esc` does nothing in normal mode while the session is idle. With a turn
  running it keeps the busy behavior.
- Any other character does nothing.

### Visual mode

Visual mode selects whole rows and extends the selection as it moves. The
normal-mode `v` key starts it at the transcript cursor. The mouse has its own
selection and never enters visual mode; see [Mouse and
clipboard](#mouse-and-clipboard).

- `j` and `k` move the selection cursor one row down and up and extend the
  selection with it. `g` `g` and `G` extend the selection to the top and the
  bottom, and the paging keys extend it one page.
- `y` copies the rows the selection covers and returns to normal mode. The copy
  takes each row as the transcript shows it: lane markers, wrapped rows, and
  separator blanks included.
- `Esc` clears the selection and returns to normal mode.
- Any other key does nothing while the session is idle, except `Ctrl-p`, which
  opens the command palette, and `Ctrl-t`, which reaches the thinking rail. With a
  turn running, the keys go to the shared keys instead.

One selection is active at a time: `v` clears a mouse selection, and a mouse
press clears the rows a `v` selection covered.

`Ctrl-t` is not a mode key: it reaches the current thinking rail from insert,
normal, and visual mode alike.

## Mouse and clipboard

The TUI captures the mouse while it runs, so the terminal's own text selection
never sees the pointer. The mouse selects cells in the transcript instead, and it
never changes the input mode: the composer keeps its mode and its draft, so a
gesture while you type leaves the text you were writing where it was.

- A left press on a transcript cell anchors a selection on that cell and gives
  the transcript the pane focus. Move while you hold the button and the selection
  follows the pointer cell by cell, in either direction. The selected cells paint
  as a highlight, and a sweep repaints at most once every 16 ms, so a fast sweep
  follows the pointer smoothly.
- A single press that releases on the same cell without moving is a click, and it
  leaves no selection. On a thinking row it toggles that rail, as the reasoning
  section above describes. A drag that starts on a thinking row selects and never
  toggles the rail.
- A second press on the same cell within 350 ms widens the press to the word under
  the pointer, and a third press widens it to the whole row. A word is a run of
  letters, digits, or any of `_ - . / @ : ~ ? & = % + #`, and a press on a blank
  cell takes the run of blanks around it, inside the row's content columns: the
  lane gutter and its markers stay out of the selection. Release in place to copy
  the word or the row, or hold that press and move to extend word by word or row by
  row. A row selection covers the row's content columns only, so the gutter columns
  are never highlighted and never copied.
- A double- or triple-click on a thinking row selects its word or its row and leaves
  the rail as it found it: only a single click toggles a rail. The first click of
  the gesture toggles the rail and the next press puts it back.
- Add `Shift` to a press to extend the selection you already have: the anchor
  stays where it is and the other end moves to the cell under the pointer.
- Release the left button to copy the selection — the release of a drag and the
  release of a double- or triple-click alike. The copy is the highlighted cells as
  the transcript shows them: the lane gutter is dropped, trailing blank padding is
  dropped, leading content cells stay, rows that one line wraps into join without a
  newline, and a newline separates two displayed rows. The selection stays
  highlighted until the next press, `Esc`, or any other key.
- Drag above the transcript's first row or below its last row and the transcript
  scrolls for you. While the button stays held — over the input box or the status
  bar too — the pane scrolls every 30 ms and the selection reaches the edge row
  under the pointer's column. The further outside the edge the pointer rests, the
  faster it scrolls: one row per tick just outside, up to five rows per tick five
  rows out or more. The scrolling stops when you release the button or move the
  pointer back into the transcript, and the drag then carries on as before.
- `Esc` clears the mouse selection and does nothing else. Any other key clears the
  highlight too and still does its own work.
- A press or a drag over the transcript does nothing while an info panel, a
  picker, or a permission card is open, or while a turn runs. The inline slash
  list belongs to the composer and passes the gesture through. A press outside
  the transcript — on the input box, the status bar, or the session banner —
  selects nothing.
- A left press on a data row inside an open picker popup moves that picker's
  selection to the row: the frame publishes which option each painted row
  selects, so a scrolled table selects the row it prints, a provider or day head
  row selects nothing, and a press off the table — its header, its hint row, the
  popup border, or anywhere outside the popup — changes nothing and leaves the
  picker open. The inline slash list answers no mouse.
- The copy goes through the clipboard backend the run resolved: `auto` (the
  default), `native`, or `osc52`. `auto` uses the OS pasteboard on a local
  session, and OSC 52 through the terminal when the session is remote or runs
  inside tmux or screen. The `--clipboard` flag and the `clipboard_mode` config
  key pin the backend; the flag outranks the key. See
  [Clipboard](@/docs/user/configuration.md#clipboard).

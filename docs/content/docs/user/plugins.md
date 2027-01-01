+++
title = "Plugins"
weight = 3
draft = false
template = "docs/page.html"

[extra]
toc = true
+++

A plugin is a directory whose entry script sits at its root: `mod.nu` in a build
with the Nushell backend, and `init.lua` in a build with the Lua backend. The
script declares what the plugin brings: tools, slash commands, a prompt
supplement, and lifecycle notifications. The host reads the declaration once and
installs each declared part on the seam that serves it.

A plugin runs in-process, in a script engine the session builds for it. It
reaches no new capability: the host decides what a script can call, and the
permission gate still covers every tool call.

## Build variants

A build carries exactly one scripting backend. The backend is chosen when the
application is built, and no configuration key selects it or changes it. A build
with the Nushell backend loads `mod.nu`; a build with the Lua backend loads
`init.lua`.

Release build sizes:

| Variant | Binary | Size |
|---|---|---|
| Nushell backend (default) | `agent` | 21.8 MiB |
| Nushell backend (default) | `nu_plugin_agent` | 19.6 MiB |
| Lua backend | `agent` | 13.5 MiB |
| Lua backend | `nu_plugin_agent` | 11.5 MiB |

The Lua variant is a release build of the workspace with the Nushell backend
disabled and the Lua backend enabled.

## Discovery

The shipped plugins live under one directory per backend: `plugins/nu/<plugin>/`
for the Nushell backend and `plugins/lua/<plugin>/` for the Lua backend. A
plugin's entry script sits at its own directory's root — `mod.nu` for the
Nushell backend, `init.lua` for the Lua backend — and every other file of that
backend sits beside it:

```text
plugins/
  nu/
    greeter/
      mod.nu        # entry script of a Nushell build
      helpers.nu    # a sibling file the entry script may use
  lua/
    greeter/
      init.lua      # entry script of a Lua build
      helpers.lua   # a sibling module the entry script may require
```

Discovery keys on the entry script alone. A Nushell plugin may hold sibling files
beside `mod.nu`, and a Lua plugin may hold sibling `*.lua` modules beside
`init.lua`, including directory packages. Those files do not change the plugin's
identity: the plugin is the directory that holds the entry script, and its name
is that directory's name.

The host scans the plugin directory recursively. Every directory that holds the
entry script of the build at its root is one plugin, at any depth; the walk
records it and does not descend into it, so a plugin's own nested entry holders —
a directory package, or its `test/` suite — are never a second plugin. A
directory without the entry script is walked on, a directory the walk cannot
read is skipped, and a directory that does not exist holds no plugins. None of
these is an error. The collected paths load in lexicographic path order, and a
symlinked directory is neither a plugin nor walked through.

The shipped tree is therefore reached with `--plugin-path <repo>/plugins`: the
walk finds the plugins of the build's own backend under it, and the other
backend's tree holds no entry script the build reads.

Nothing in `config.toml` names a plugin: the plugin's own manifest declares its
name, version, capabilities and tools.

The plugin directory resolves in this order, highest first:

1. `--plugin-path <dir>`
2. `AGENT_PLUGIN_PATH`
3. `[plugins].path` in `config.toml` — relative to the config directory, or absolute
4. the config directory's own `plugins` subdirectory

`discover_plugins` (`crates/agnt-runtime/src/plugin/discovery.rs`) scans the
directory. `PluginsConfig::resolve_dir` (`crates/agnt-runtime/src/config/plugin.rs`)
picks it.

See [`[plugins]`](@/docs/user/configuration.md#plugins) for the table reference.

## The plugin script

The plugin declares itself with a manifest. In a Nushell plugin the `mod.nu`
declares that manifest with a `plugin_manifest` command that returns one record:

```nu
def plugin_manifest [] {
    {
        name: "greeter"
        version: "0.1.0"
        capabilities: ["on_agent_stopped"]
        tools: [
            {
                name: "greet"
                description: "Greet one person by name."
                parameters: {
                    type: "object"
                    properties: {
                        name: { type: "string" description: "The name to greet." }
                    }
                    required: ["name"]
                }
            }
        ]
    }
}
```

In a Lua plugin the `init.lua` calls the host function `plugin_manifest` once
with the manifest table:

```lua
plugin_manifest({
    name = "greeter",
    version = "0.1.0",
    capabilities = { "on_agent_stopped" },
    tools = {
        {
            name = "greet",
            description = "Greet one person by name.",
            parameters = {
                type = "object",
                properties = {
                    name = { type = "string", description = "The name to greet." },
                },
                required = { "name" },
            },
        },
    },
})
```

A Lua script that never calls `plugin_manifest` fails the load. Lua draws no line
between a list and a record, so every empty table becomes an empty list: both
`capabilities = {}` and a nested `properties = {}` reach the host as `[]`.

Both forms declare the same record. A tool declares no capability: its own name is
the handler the host calls.

| Field | Type | Meaning |
|---|---|---|
| `name` | string | The plugin's name, as its handler failures report it. |
| `version` | string | The plugin's own version. The host carries it and does not read it. |
| `capabilities` | list of capability names | The seams this plugin feeds. Each name occurs once. |
| `tools` | list of tool records | Each tool has `name`, `description`, a JSON Schema `parameters` record, an optional `preview` handler name, and the optional `redraw` flag that re-renders that preview on a resize or a theme change. |
| `commands` | list of command records | Each command has `name`, `description`, `instruction`, and a `tools` list. A plugin that declares no command omits the key. |

The host parses the script once, at load time, and keeps the converted manifest.
No seam reads the script again. Under the Lua backend the engine also keeps the
Lua state resident: the script's top level runs once per engine at load time,
and every later call invokes a function that state already holds.

Under the Nushell backend the script is the plugin's `mod.nu`. The host reads it
from its own path, so a `use` statement resolves against the plugin directory and
not the session's working directory: `use helpers.nu *` finds the `helpers.nu`
that sits beside the `mod.nu`.

Under the Lua backend the script is the plugin's `init.lua`, and the host roots
both `package.path` templates at the plugin directory
(`<dir>/?.lua;<dir>/?/init.lua`) ahead of the inherited default, so
`require("helpers")` finds `helpers.lua` beside `init.lua` and
`require("pkg")` finds `pkg/init.lua`, though a plugin directory whose name
contains `;` splits the Lua path template (no escape exists) and is unsupported.

`MANIFEST_COMMAND` in `crates/agnt-runtime/src/plugin/declaration/mod.rs` names the
command. `crates/agnt-runtime/src/plugin/declaration/convert.rs` converts the
record, and `crates/agnt-runtime/src/plugin/declaration/check.rs` checks it. Under
the Lua backend `crates/agnt-runtime/src/plugin/lua/declarations.rs` reads the
table the script handed `plugin_manifest`.

### Capability names

The capability name is the wire name of a `PluginCapability` variant
(`crates/agnt-kernel/src/plugin.rs`). A name that matches no variant fails the
load, so a misspelled capability never runs as an unknown capability.

| Capability | Handler the host calls |
|---|---|
| `on_prompt` | `on_prompt` |
| `on_turn_started` | `on_turn_started` |
| `on_turn_completed` | `on_turn_completed` |
| `on_tool_started` | `on_tool_started` |
| `on_tool_completed` | `on_tool_completed` |
| `on_session_started` | `on_session_started` |
| `on_session_ended` | `on_session_ended` |
| `on_permission_requested` | `on_permission_requested` |
| `on_permission_decision_timed_out` | `on_permission_decision_timed_out` |
| `on_permission_decision_submitted` | `on_permission_decision_submitted` |
| `on_permission_decision_ignored` | `on_permission_decision_ignored` |
| `on_permission_request_cancelled` | `on_permission_request_cancelled` |
| `on_permission_auto_resolved` | `on_permission_auto_resolved` |
| `on_compaction_started` | `on_compaction_started` |
| `on_compaction_completed` | `on_compaction_completed` |
| `on_compaction_failed` | `on_compaction_failed` |
| `on_agent_switched` | `on_agent_switched` |
| `on_model_switched` | `on_model_switched` |
| `on_agent_started` | `on_agent_started` |
| `on_agent_stopped` | `on_agent_stopped` |

Every capability names one handler, and that handler is the capability's own wire
name, so the script spells one name and not two. A tool declares no capability:
its own name is the handler the host calls.

The handler name is a convention, not a field: the host derives it from the
capability. In a Nushell plugin the handler is the command of that name, and in a
Lua plugin it is the global function of that name. A declared capability whose
handler the script does not define fails the load. A declared tool whose name is
not a handler the script defines fails the load too. The same check rejects a
capability the manifest lists twice, because every seam iterates the list: a
repeated `on_prompt` would augment each prompt twice.

A Lua plugin defines its handlers as global functions:

```lua
function on_agent_stopped(context)
    log.info("stopped in " .. context.cwd)
end
```

The host collects the globals a Lua script binds to functions, and matches the
declared capabilities, tools and previews against those names
(`crates/agnt-runtime/src/plugin/lua/script.rs`).

### Handler context

Under the Nushell backend the host binds a command's arguments by parameter name.
An `on_prompt` or lifecycle command takes one positional parameter named
`context`; a script that names it anything else fails the call. A declared tool
takes the parameters named in its schema.

Under the Lua backend the host passes the record as one table argument. A Lua
handler, tool or preview takes its values positionally, because Lua gives the host
no parameter signature to read. An `on_prompt` or lifecycle function takes the
context table in its one parameter, so `function on_prompt(context)` reads
`context.prompt`. A declared tool takes its arguments in the alphabetical order of
their names: declare the parameters in that order. A tool with the properties `x`
and `y` is `function add(x, y)`.

| Handler | Context record |
|---|---|
| a declared tool | the tool's own parameters, by the names in its schema |
| `on_prompt` | `prompt` (the turn's prompt) and `augmentation` (what the handlers before it composed) |
| the lifecycle handlers | `cwd`, `prompt`, `agent`, `model`, `session_id`, `timestamp`, and `payload` — the record below |

A lifecycle handler's answer is discarded. An `on_prompt` handler's answer is the
augmentation text, or nothing, which contributes nothing.

#### The lifecycle context

Every lifecycle handler reads one `LifecycleContext`
(`crates/agnt-runtime/src/plugin/events.rs`). The observer stamps the record once
per event, so a handler reads what the producer knew and derives nothing itself.

| Field | Value |
|---|---|
| `cwd` | The session's working directory, as the handler sees it. |
| `prompt` | The prompt of the turn the observer last saw start. It is empty until the first turn starts, and empty for `on_agent_started` and `on_agent_stopped`. |
| `agent` | The agent identity active at dispatch, or `null` when the host does not know it. |
| `model` | The model identity active at dispatch, or `null` when the host does not know it. |
| `session_id` | The session the event belongs to. It is empty until a session starts, and empty for the two agent-class events. |
| `timestamp` | When the producer dispatched the event, as RFC 3339. |
| `payload` | The event's own data, as the record the bus carried it in holds it. See the keys below. |

#### `payload` keys

The `payload` value is the record's own data: raw arguments, counts, deltas, and
enumerated names. It holds no rendered text and no truncated copy, so a handler
derives whatever it prints. `payload` is `null` for an event whose record names no
data of its own. `crates/agnt-runtime/src/plugin/observer/payload.rs` holds the
mapping.

| Capability | `payload` keys |
|---|---|
| `on_turn_started` | `task_id` |
| `on_turn_completed` | `tool_calls`, `input_tokens`, `output_tokens`, `total_tokens`, `cost`, `cost_complete`, `duration_ms` |
| `on_tool_started` | `name`, `source`, `arguments` |
| `on_tool_completed` | `name`, `source`, `arguments`, `success`, `error_kind`, `message` |
| `on_session_started` | `session_id`, `hydrated` |
| `on_session_ended` | `session_id`, `input_tokens`, `output_tokens`, `total_tokens`, `cost`, `cost_complete` |
| `on_permission_requested` | `request_id`, `tool_key`, `source`, `mode`, `matched_rule_identity`, `scope`, `target_field`, `pattern`, `summary` |
| `on_permission_decision_submitted` | `request_id`, `decision`, `matched_rule_identity` |
| `on_permission_decision_timed_out` | `request_id` |
| `on_permission_decision_ignored` | `request_id`, `reason` |
| `on_permission_request_cancelled` | `request_id`, `matched_rule_identity` |
| `on_permission_auto_resolved` | `matched_rule_identity`, `action`, `reason` |
| `on_compaction_started` | `source` |
| `on_compaction_completed` | `source`, `summary` |
| `on_compaction_failed` | `source`, `message` |
| `on_agent_switched` | `from`, `to` |
| `on_model_switched` | `from`, `to` |
| `on_agent_started` | `mode` |
| `on_agent_stopped` | `reason` |

A key that names an enumeration carries the variant's wire name: a tool `source`
is `closure`, `builtin`, `mcp`, or `unknown`; an `error_kind` is `invalid_args`,
`timeout`, `cancelled`, `not_found`, `permission_denied`, `rate_limited`,
`provider`, `network`, `other`, or `denied`; a compaction `source` is `auto` or
`manual`; an `action` is `allow` or `deny`.

## The three seams

### 1. Tools

Every record in `tools` becomes a tool on the session's tool server. The model
calls it like any other tool, and the host evaluates the script's handler of that
name with the model's JSON arguments. The host registers these entries from the
`tools` list itself, and no capability announces the contribution. In a Nushell
plugin the command's positional parameter names must match the property names in
the declared schema; the values bind by name.

In a Lua plugin the body of a declared tool is the global function of the tool's
own name:

```lua
function greet(name)
    return "hello, " .. name .. "!"
end
```

A tool whose name is not a Lua identifier, such as `plugin-scribble`, is bound
explicitly:

```lua
_G["plugin-scribble"] = function()
    return "scribbled"
end
```

A Lua tool answers a string, a number, a table or nil, and each becomes JSON
text, a JSON number, a JSON value or null. An empty table answers `[]`. A Lua tool
that cannot answer raises: `error("the message")` fails the call.

The handler's answer becomes the tool result. A tool therefore passes the same
permission gate, the same result truncation, and the same transcript rendering as
a builtin tool. `PluginHost::register_tools`
(`crates/agnt-runtime/src/plugin/loader/plugin.rs`) builds the dynamic tool;
`positional_arguments` (`crates/agnt-runtime/src/plugin/engine/session.rs`) binds
the arguments on the Nushell backend, and
`crates/agnt-runtime/src/plugin/lua/engine.rs` binds them on the Lua backend.

#### The pre-gate preview

A tool may name a second command in its manifest entry:

```nu
{
    name: "render_mermaid"
    description: "Render the mermaid diagram source into a character-cell card the terminal draws; the call writes nothing. A leading YAML frontmatter block — an open `---` line, any body, a closing `---` line — is accepted and ignored; a `---` without its closing `---` is not frontmatter. Flowchart: `graph` or `flowchart` with direction TB (or TD), BT, LR, RL; node text square `a[text]`, round `a(text)` or curly `a{text}`, stadium `a([text])`, subroutine `a[[text]]` or cylinder `a[(text)]`, hexagon `a{{text}}`, parallelogram `a[/text/]` or `a[\\text\\]`, trapezoid `a[/text\\]` or `a[\\text/]`, asymmetric `a>text]`; edges `A --> B`, `A --- B`, `A -.-> B`, chains `A --> B --> C`, node lists `A & B --> C & D` (every listed node joins every other), labelled `A -->|text| B`, `A -- text --> B`, `A -. text .-> B`, `A -.->|text| B`; an edge whose separator carries no `>` (`A --- B`) draws no head at its target — the run's own line reaches the wall — and `A <-- B` draws the head at the source alone; arrowheads at both ends `A <--> B`; circle or cross end glyphs `A o--o B`, `A x--x B`, `A o-->o B`, `A x-->x B`, `A o-->x B`, `A --o B`, `A --x B`; each of them also with pipe labels: `A <-->|text| B`, `A o--o|text| B`, `A x--x|text| B`, `A o-->o|text| B`, `A x-->x|text| B`, `A o-->x|text| B`, `A --o|text| B`, `A --x|text| B`; dotted end glyphs `A <-.-> B`, `A o-.o B`, `A x-.x B`, `A o-.-> B`, `A x-.-> B`, with pipe labels `A <-.->|text| B`, `A o-.o|text| B`, `A x-.x|text| B`, `A o-.->|text| B`, `A x-.->|text| B`; thick links `A ==> B` and the headless `A === B`, labelled thick `A == text ==> B` and `A ==>|text| B`; `subgraph id [title]` closed by `end`, nested to any depth, `direction` inside honored; `style` and `classDef` lines accepted and ignored; `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text). State: `stateDiagram` or `stateDiagram-v2` top to bottom, `[*]` as the start and final pseudo-states, transitions `A --> B` and `A --> B: label`, aliases `state <id> as <alias>`, quoted-first aliases `state \"<text>\" as <id>` (the quoted text shows in place of the id), and description lines `<id>: <text>` (the alias or description shows in place of the id), composite `state id { ... }`, fork and join annotations `state <id> <<fork>>` and `state <id> <<join>>` drawn as a one-row bar, notes `note left of <id>: <text>` and `note right of <id>: <text>` drawn as a note row under their state's box. Sequence: `sequenceDiagram` or `sequence`, `participant x` and `participant x as alias`, `actor x` and `actor x as alias`, messages `A->B: text`, `A-->B: text`, `A->>B: text`, `A-->>B: text`, `autonumber`, notes `note over A, B: text`, `note left of A: text` and `note right of A: text`; frames `alt` with `else` branches, `opt`, `loop`, `par` with `and` branches, `break`, and `rect` (its colour argument ignored), nested to any depth, closed by `end`; activation suffixes `A->>+B: text` (activates the target) and `A->>-B: text` (deactivates the sender), standalone activation statements `activate <id>` (opens the bar) and `deactivate <id>` (closes it), participant lifecycle `create <id>` and `destroy <id>`, the keyword forms `create participant <id>`, `create actor <id>` (the actor keyword draws the face), `destroy participant <id>` and `destroy actor <id>`; a created lane needs no message (`create <id>` renders the lane and its box); `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text); an activation whose matching deactivation never lands rejects the block. Pie: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` rejects. Swimlanes: `swimlane` with the flowchart's optional direction, over the flowchart body (`subgraph id [title]` lanes closed by `end`, nodes and edges), drawn exactly as the flowchart's containers are. Usecase: `usecase` with the flowchart's optional direction, over flowchart nodes, `actor <id>` or `actor <id> as <text>`, `systemBoundary <id>` or `systemBoundary <id>[<title>]` containers closed by `end`, and flowchart edges. Architecture: `architecture-beta` or `architecture`, with `group <id>[(<icon>)][<label>]`, `service <id>[(<icon>)][<label>]` and `junction <id>` declarations whose `in <group>` names the container they draw in, and side-lettered edges `<a>:<X> -- <Y>:<b>` whose letters drop and whose `<` and `>` heads map to the flowchart's `---`, `-->`, `<--` and `<-->` forms; an icon drops and only the label draws. Agentflow: `agentflow` or `agentflow-beta` with the flowchart's optional direction, over flowchart nodes and edges, `flow <id>` or `flow <id>[<title>]` containers closed by `end`, `@{ shape: <alias> }` node tails — `task`, `tool`, `input`, `decision`, `refdoc` and `action` map to the engine's round, subroutine, leaning, curly, stadium and hexagon boxes — and the `-.-` headless dotted edge. Block: `block` or `block-beta` with a `columns <n>` line (required before the first block; `columns auto` rejects), blocks `a` or `a[label]` with an optional `:<n>` span, `space` cells, `block:<id>[:<span>]` composites closed by `end`, flowchart edges between boxes that share a row or a column drawn as a straight run and between boxes that share neither drawn as a one-bend elbow that leaves the source box centre and heads into the target box centre, and `style`/`classDef` lines accepted and ignored. Class: `classDiagram` or `classDiagram-v2` with `class <id>[\"<label>\"]` boxes, a `{ ... }` body whose lines become member rows and `Foo : member` lines, relations `<|--`, `--|>`, `*--`, `--*`, `o--`, `--o`, `-->`, `<--`, `..>`, `<..`, `--` and `..` drawn with their end glyphs, cardinalities folded into the edge label as `<left> · <right>`, and `note for <id> \"text\"` and floating `note \"text\"` rows, `namespace <name> { ... }` containers holding the classes, edges and notes inside them, and `~T~` generic text on titles and members drawn as written. ER: `erDiagram` with entity boxes and their `{ <type> <name> ... }` attribute rows as written, relations `<entity> <end>--<end> <entity> : <label>` whose ends are `||`, `|o`, `}o` and `}|` (and their mirrored right-side spellings) drawn with the bar, circle and crow's-foot glyphs, and `..` for a dotted relation. Requirement: `requirementDiagram` with `requirement`, `functionalRequirement`, `interfaceRequirement`, `performanceRequirement`, `physicalRequirement`, `designConstraint` and `element` boxes whose `{ ... }` field lines draw as written, each box titled with its kind and carrying its name as the first row, and `<a> - <rel> -> <b>` relations with `contains`, `copies`, `derives`, `satisfies`, `verifies`, `refines` or `traces`. C4: `C4Context`, `C4Container`, `C4Component`, `C4Dynamic` or `C4Deployment` with `Person`, `System`, `SystemDb`, `SystemQueue`, `Container`, `ContainerDb` and `ContainerQueue` boxes (and their `_Ext` forms) whose rows carry the label, a `Container`'s tech and the description, `System_Boundary(alias, <label>) { ... }`, `Enterprise_Boundary(alias, <label>) { ... }` and `Container_Boundary(alias, <label>) { ... }` containers, and `Rel(a, b, <label>)` edges — `BiRel` with an arrow at both ends, and the directed `Rel_R`, `Rel_L`, `Rel_B` and `Rel_D` forms with the side they name. Mindmap: `mindmap` with an indentation tree — the first line the root, each later line one level deeper where indented deeper, a sibling at the same indent, closing nesting where indented less — whose nodes are bare text, quoted text, `id[\"Label\"]` or round `(text)`, a `::icon(...)` suffix dropped, drawn with the root top-centre and its children alternating left and right on one rail a side. Gitgraph: `gitGraph` or `gitgraph` with `commit` (optional `id:`, `tag:`, `type:` and `order:` attributes — `type` and `order` accepted and ignored), `branch <name>`, `checkout <name>` and `merge <name>` (optional `id:`), drawn as a row per branch and a column per commit or merge, the id above the dot and the tag below. Timeline: `timeline` with period lines `<period> : <event> : <event>` — the text before the first `:` the period, the rest its events split on `:` and trimmed, a line without `:` a period with no events — drawn as a column per period in declaration order, its period in a header box over one plain text row per event, each band as wide as its longest line; `title <text>` and `section <text>` accept and draw nothing, and a colour statement rejects. TreeView: `treeView` or `treeView-beta` read from either input mode — indentation (tabs expanded to spaces first), or box-drawing connectors `├──`, `└──`, `┣━━` and `┗━━` whose connector column is the depth — drawn as one row per node, the root bare and every other row prefixed by `│ ` for each ancestor that has a later sibling and then `├─ ` or `└─ `, a trailing `/` and a quoted label drawn as written; the suffixes `:::class` and `icon(name)` accept and draw nothing, `## text` draws on its own row under the label, and a node that jumps more than one level rejects. Kanban: `kanban` with an indentation body — depth-1 lines name the columns and deeper lines the cards of the column before them, a line's `@{ ... }` suffix accepted and drawn as nothing, a quoted text and `id["Label"]` drawn as its label — drawn as one box per column side by side in declaration order, the column name the title row and one row per card under it. Any other source, or any unsupported line inside an accepted family, fails the call with a three-line error: `cannot render: <first statement>`, then `line <N>: <statement>` and `why: <reason>`."
    preview: "render_mermaid_preview"
    redraw: true
    parameters: { type: "object" }
}
```

Edges in and out of subgraph containers anchor at the container wall and never
cross it, so these cards deviate from mermaid's own picture, which draws such
edges through the border to the member.

The `preview` value names a handler in the same script. The host calls it with
the tool's own arguments before the permission gate settles the call, and its
answer is the card the surface shows above the call: text the script already
rendered for a terminal, drawn one row per line. The preview handler renders and
does not write, and it runs under the same interrupt class as the tool call it
describes, so a cancelled turn stops it at its next check.

In a Lua plugin the `preview` value names a second global function:

```lua
plugin_manifest({
    name = "prose",
    version = "0.1.0",
    capabilities = {},
    tools = {
        {
            name = "prose",
            description = "Write about a topic.",
            preview = "prose_preview",
            parameters = {
                type = "object",
                properties = { topic = { type = "string" } },
                required = { "topic" },
            },
        },
    },
})

function prose(topic)
    return "wrote about " .. topic
end

function prose_preview(topic)
    return "Would write about " .. topic .. "."
end
```

The card is computed whether or not the policy asks. When the policy asks, the card
rides the permission request the surface prompts on. When the policy resolves the
call without asking — an allow rule, or a remembered grant — the card rides the
auto-resolved record instead, so the decision the user reads carries the preview it
would have prompted with.

A `preview` name that is not a handler the script defines fails the load. A preview
handler that fails or runs past `exec_timeout` is logged and skipped, and the gate
runs without a card. A tool that declares no `preview` has no card.

A preview that depends on the terminal it is drawn into opts into being drawn
again: `redraw: true` in the same manifest entry, beside `preview`. While such a
call waits at the gate, a resize or a theme change re-runs its `preview` handler
under the session's new width and palette, and the refreshed card replaces the one
on the call. The refresh is live-only — nothing is written — and a call that has
settled keeps its card: only a call still waiting is re-rendered. A tool that
declares `redraw` without a `preview` declares nothing to re-run, so the flag stays
inert.

Declaring `preview` also shortens the tool's row: a call that carries a card, or the
completion body that replaced it, renders the tool's name alone, and the content
below carries what the arguments would have said.

A reloaded session draws its cards again. The store keeps the permission facts and
never the rendered card, so replay re-derives it from the arguments the store kept:
the host runs the tool's `preview` handler again, under the same deadline and the
same interrupt class, and the answer becomes the card the row shows. A `nu` call's
card comes from the command its stored arguments name, extracted without an engine.
A builtin that plans content against the file system, `edit`, draws no card on
replay — the stored result already carries the diff — and neither does a call whose
plugin this session did not load: the facts still load, and the row keeps the result
the store holds.

A card's cells are counted in graphemes, one to a cell, under the Narrow width
assumption — every glyph is one cell wide whatever its East-Asian-Ambiguous width.
A terminal configured for wide ambiguous cells draws the glyphs these cards are
built from, `▶ ◀ ▮ ● ◉ …`, two cells wide, so a row that fits here can fold there.
Each row also settles its own parts, so a family's card need not grow evenly with
the width: a pie row's percent is shown at width 21, absent at 22, and shown again
at 23, because every row takes the widest form its own cells afford.

#### The result record

A tool's answer is its result. An answer record with a `display` field also draws
a body under the call. In a Nushell plugin:

```nu
def render_mermaid [content: string] {
    { result: "rendered" }
}
```

In a Lua plugin:

```lua
function render_mermaid(content)
    return { result = "rendered" }
end
```

A tool that cannot answer fails the call instead: `error make { msg: … }` in a
Nushell body and `error("…")` in a Lua body raise, and the message names the
failure the model reads. The
call settles as a failure through the error record, and the turn continues. The
TUI keeps the failure glyph (✕) and the row's card, and draws no failure body.
The record's kind and sentence still reach three readers: the model's error face,
the TTY's `--very-verbose` completion row (`kind=… message=…`), and the ACP
client's call content. The mermaid tool fails an undrawable source this way,
naming the block's first statement, then the offending statement with its line and
the reason.

`display` is a host-known contract field: a tool may carry it for surface-side
enrichment, and no bundled plugin answers it today.

`display` is preformatted terminal text, drawn one row per line and not
highlighted. `result` is the line the model reads. The whole `{ result, display }`
record is the tool's result text — the host stringifies it — so the model reads
`display` too.

A result whose `display` is absent, `null`, or not a string draws no body: the call
is silent on the surface and its result is the model's alone to read.

### 2. The `on_prompt` filter

A plugin that declares `on_prompt` adds a turn-scoped section to the prompt of
every turn. The composed text rides the turn: it is a text section of the
turn's user message, ahead of the prompt, and never a part of the system block.
The handler runs before the model call, in load order, and reads what the
handlers before it composed.

In a Lua plugin the filter is the global function `on_prompt`, which takes the
context table and answers the augmentation text:

```lua
function on_prompt(context)
    return "RECALL[" .. context.prompt .. "]: the user prefers tea"
end
```

A handler that answers nothing composes no augmentation.

The composed augmentation fills a token budget. Four characters count as one
token. An augmentation that would cross the budget is cut at it, and no handler
declared after it runs. `PromptFilters::compose`
(`crates/agnt-runtime/src/plugin/on_prompt.rs`) runs the step.

The budget resolves in this order, highest first:

1. `--on-prompt-budget-tokens <int>`
2. `AGENT_ON_PROMPT_BUDGET_TOKENS`
3. `on_prompt_budget_tokens` in `config.toml`
4. the built-in default `4096` — `ON_PROMPT_BUDGET_TOKENS` in
   `crates/agnt-runtime/src/plugin/on_prompt.rs`

See [`on_prompt` budget](@/docs/user/configuration.md#on-prompt-budget).

A handler that errors is logged and skipped. The turn continues with the prompt
the other handlers composed, so a failing plugin never stops a turn.

### 3. Lifecycle notifications

The nineteen lifecycle capabilities subscribe to the session's own events. The
observer delivers each one in-process, in load order, and awaits the handler under
a wall-clock deadline.

| Capability | Moment |
|---|---|
| `on_turn_started`, `on_turn_completed` | The turn's own steps, from the session's lifecycle spine. |
| `on_tool_started`, `on_tool_completed` | One tool call's start and end, from the session stream. |
| `on_session_started`, `on_session_ended` | The session opens and closes. |
| `on_permission_*` | One permission decision's six outcomes. |
| `on_compaction_started`, `on_compaction_completed`, `on_compaction_failed` | A compaction sweep. |
| `on_agent_switched`, `on_model_switched` | The session switched agent or model. |
| `on_agent_started`, `on_agent_stopped` | The process started and is shutting down. |

Every handler is observe-only. It may journal, announce, or audit, and none of
that is a write the turn depends on: a handler that fails, or runs past its
deadline, is logged and the turn and session continue. Every matching handler
runs even when an earlier one failed, so one plugin's failure never silences
another plugin.

In a Lua plugin a lifecycle handler is the global function whose name is the
capability's wire name: `on_agent_started` for the capability `on_agent_started`.
It takes the context table as its one argument, and its answer is discarded.

```lua
function on_agent_started(context)
    log.info("started in " .. context.cwd)
end
```

The deadline bounds a Lua handler as it bounds a Nushell one:
`crates/agnt-runtime/src/plugin/lua/engine.rs` runs every handler under the
session's `exec_timeout`.

The observer (`crates/agnt-runtime/src/plugin/observer/`) folds two channels:
the session's `Stream` and `LifecycleTx` for the seventeen session-class events,
and the process-wide agent channel for the two agent-class ones. The session's
handlers are dispatched by `LifecycleHandlers::dispatch`
(`crates/agnt-runtime/src/plugin/events.rs`).

**Turn and process brackets are authoritative checkpoints.** A plugin may treat
`on_turn_completed` and `on_agent_stopped` as an unconditional repaint of its own
state: whatever per-event beat it missed — a settle dropped under lag, a gate
cancelled before its decision — never outlasts the next bracket, and the pane it
draws from that bracket is the post-turn state.

## Commands

A command is a slash label the user invokes. The plugin declares it in the
`commands` list, and the session registers the name in its command registry when
the plugin loads:

```nu
def plugin_manifest [] {
    {
        name: "team"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "roster"
                description: "List the team roster."
                parameters: { type: "object" }
            }
        ]
        commands: [
            {
                name: "team"
                description: "Show the team roster."
                instruction: "List the team roster and summarize it."
                tools: ["roster"]
            }
        ]
    }
}

def roster [] {
    ["ada" "grace"]
}
```

The same declaration in a Lua plugin. The empty `capabilities` table reaches the
host as an empty list:

```lua
plugin_manifest({
    name = "team",
    version = "0.1.0",
    capabilities = {},
    tools = {
        {
            name = "roster",
            description = "List the team roster.",
            parameters = { type = "object" },
        },
    },
    commands = {
        {
            name = "team",
            description = "Show the team roster.",
            instruction = "List the team roster and summarize it.",
            tools = { "roster" },
        },
    },
})

function roster()
    return { "ada", "grace" }
end
```

| Field | Type | Meaning |
|---|---|---|
| `name` | string | The command's label, without the `/` the surface renders. |
| `description` | string | What the command does, as the surface lists it. |
| `instruction` | string | The text the model is told when the command runs. |
| `tools` | list of tool names | The tools the command advertises. Display and validation data only. |

A command names no handler: the model drives the command's tools through the tool
seam. Every tool the plugin declares is registered whether or not a command names
it, and a command that names a tool the plugin does not declare fails the load.

An invocation is `/` and the command's name, followed by optional arguments. The
session keys the first token into the registry and submits the command's
`instruction`, followed by the arguments the user typed, as the turn's prompt. A
bare invocation submits the instruction alone. The session resolves no other
step: the composed text is the prompt the turn runs.

### Reserved names

A command's name may not repeat a host slash label: `/compact`, `/uncompact`,
`/mcp`, `/help`, `/stats`, `/status`, `/models`, `/agent`, `/new`, `/session`,
`/theme`, `/skills`, `/plugins`, `/tools`. It may not repeat a name an earlier
plugin registered in the session either. Either collision skips the plugin, and
a skip registers none of that plugin's commands.

A name that is empty, or that already carries the `/`, fails the load. So does a
name the same manifest lists twice.

The parse (`crates/agnt-runtime/src/plugin/declaration/mod.rs`) rejects the unusable
names, and `PluginHost::register_commands`
(`crates/agnt-runtime/src/plugin/loader/plugin.rs`) holds the two collision
checks.

## Host commands

The host's own surface is the only route to host state. A Nushell plugin calls
three commands the session's engine registers beside the Nushell families: `log`,
`agent-config` and `exec`. A Lua plugin calls four globals the host registers in
its state: `log`, `ui`, `config` and `exec`. Neither surface can write: the log
sink is the only thing a script reaches that the host owns.

### `log`

```nu
log info "greeter started"
```

```lua
log.info("greeter started")
```

`log <level> <message>` writes one line to the host's log sink, with the target
`plugin`. The level is one of `error`, `warn`, `info`, `debug`, `trace`. The sink is
the `log` crate, so the line lands in the instance log file beside the host's own
lines. `LogDecl` (`crates/agnt-runtime/src/plugin/host/log.rs`) implements it.

A Lua plugin writes the same line through `log.info`, `log.warn` or `log.error`:
those three levels are the ones the Lua bridge offers
(`crates/agnt-runtime/src/plugin/lua/bridges.rs`).

### `agent-config`

```nu
agent-config theme | get theme
agent-config session-store
```

`agent-config [field]` reads the session's resolved configuration. It is read-only:
there is no setter, and the record holds no provider block, no vault entry and no
raw `[permissions]` table.

| Field | Value |
|---|---|
| `agents` | record with `planner-enabled`, `maker-enabled`, `default`, `fallback` |
| `personas` | the persona slugs the session can spawn: the stem of every `.md` file in the persona directory, apart from `AGENTS.md` |
| `plugins` | the `[plugins]` table as written: `path` and `exec-timeout` |
| `theme` | the configured theme, or null |
| `a2a-enabled` | bool |
| `session-store` | `sqlite` or `memory` |
| `highlight-languages` | the configured list, or null |
| `terminal-width` | the terminal's column width, as the surface last reported it |
| `palette` | the resolved palette: a record of slot name → `[r, g, b]`, with `markdown` a nested record of the same shape and `diff_context` null when the theme has none |

With no argument the command returns the whole record. An unknown field name is an
error that lists the readable fields. `AgentConfigDecl`
(`crates/agnt-runtime/src/plugin/host/config.rs`) implements it.

A Lua plugin reads the same nine keys through the `config` bridge:

```lua
local theme = config.get("theme").theme
local all = config.get()
```

`config.get(field)` answers that one setting under its own name, so
`config.get("theme")` answers the table `{ theme = "dracula" }`. A call with no
field answers all nine keys. An unknown field raises, and the failure names the
readable keys. The table above is the one list both surfaces answer
(`crates/agnt-runtime/src/plugin/host/settings.rs`).

The last two fields are the session's display context rather than its
configuration: they change while the session runs, and the surface publishes them
as the terminal resizes and the theme changes.

### `ui`

A Lua plugin reads the display context from the `ui` bridge:

```lua
local columns = ui.width()
local palette = ui.palette()
```

`ui.width()` answers the terminal's column width as the surface last reported it,
and `ui.palette()` answers the resolved palette in the shape the `palette` key of
`config.get()` holds. Both read the display context at each call, so a plugin
renders for the terminal the session draws into right now
(`crates/agnt-runtime/src/plugin/lua/bridges.rs`). A Nushell plugin reads the same
two values as the `terminal-width` and `palette` fields of `agent-config`.

### `exec`

```nu
exec "git status --short"
exec "npm test" --timeout 300
```

`exec <command> [--timeout <seconds>]` runs one command line through the platform
shell (`sh -c` on Unix, `cmd /C` elsewhere) and returns a record with `exit_code`,
`stdout`, and `stderr`. The child starts in the session's working directory. The
wall clock defaults to 120 seconds.

On Unix the child leads its own process group. A cancelled turn or an expired
deadline kills the whole group, so no process the command started survives it.
Elsewhere the child leads no group and the agent sends no kill signal: it drains
the streams, waits for the child to exit, and a process the command started can
outlive the call. Both cases answer the script with an error.

`ExecDecl` (`crates/agnt-runtime/src/plugin/host/exec.rs`) implements it. The
session registers this command, never Nushell's process-replacing `exec`.

A Lua plugin runs one command line through the `exec` bridge:

```lua
exec("git status --short")
exec("npm", { "test" })
```

`exec(cmd, args?)` answers the table `{ stdout, stderr, exit_code }`. A call with
no argument runs `cmd` as one whole command line; a call with an argument list
quotes each argument and joins them, so no argument reaches the shell as more than
one word. The call runs through the platform shell in the session's working
directory, under the host's default deadline of 120 seconds and the turn's
interrupt, so a cancelled turn kills the child's process group as it does for a
Nushell plugin. A command that fails still answers its record
(`crates/agnt-runtime/src/plugin/lua/bridges.rs`).

## What a script can call

### The Lua state

A Lua plugin runs in a Lua 5.4 state built once, at the plugin's declaration: the
script's top level runs once per engine, and every later call invokes a function
that state already holds, so a global the script sets outlives a call. The state
carries the standard library and the host's four bridges `log`, `ui`, `config`
and `exec`. Those bridges are the only route to host state.

`os.exit` is refused. A call to it fails with the sentence `the plugin may not
exit the host`, at the plugin's declaration as at any evaluation, so a plugin can
never end the agent process. The rest of `os` stays, so `os.clock` answers as in
Lua, and the `io` library is reachable
(`crates/agnt-runtime/src/plugin/lua/script.rs`).

### The Nushell engine

The engine registers the real Nushell command families: data filters, strings,
math, formats, conversions, bytes, paths, date and hash, generators and env,
filesystem, and network. A script that reaches for `open`, `where`, `each`,
`from json`, or `http get` finds the command it would find in Nushell itself.

The engine registers no process or terminal family: `exit`, the job family,
`start`, `watch`, the clipboard, input, and index families are absent.
Registration is the gate — a command that is not registered does not exist in the
session. `register_surface` (`crates/agnt-runtime/src/plugin/engine/surface.rs`)
holds the list.

A script runs an external binary with `^binary` (or `run-external`), because the
engine registers nushell's `run-external`. The child gets the session's env, not
the host's raw process env: that env is a copy of the host environment with
`$env.PWD` set to the session's working directory, so a bare name resolves and a
marker reads as it does in the host. Unlike `exec`, the child leads no process
group, so a cancelled turn does not reach it.

A script captures that child with `^binary | complete`: the command returns the
record `{stdout, stderr, exit_code}`, so a plugin reads what the child wrote and
how it ended without a `try` wrapper. The captured child is the one `^binary`
starts, with the same session env handover. A plugin that defines its own
`complete` in its script keeps its own definition: the declaration the script
makes is the one the session calls.

Each plugin runs in an engine of its own, so its declarations, variables, and env
reach no other plugin and never the host process. `$env.X = …` lands in that
plugin's stack. The env starts as a copy of the host process environment —
`PATH`, `HOME`, the markers a multiplexer exports (`HERDR_PANE_ID`,
`HERDR_SOCKET_PATH`, `HERDR_SESSION`, `HERDR_WORKSPACE_ID`, `REX_BLOCK`), and every
other variable the host names — with `$env.PWD` overwritten by the session's
working directory. The handover is read-only and one way: a plugin can read every
variable the host exports, including any token or credential in it, and nothing a
plugin writes to its `$env` reaches the host.

### Session environment variables

The bundled plugins this section describes live under the backend trees —
`plugins/nu/teams`, `plugins/nu/mermaid`, `plugins/lua/mermaid`,
`plugins/nu/terminal-report` and `plugins/lua/terminal-report`. Each loads in the
backend whose tree it sits in: a Nushell build loads `teams` from
`plugins/nu/teams/` and a Lua build loads its twin from `plugins/lua/teams/`, the
same for `terminal-report`, while `mermaid` sits in both trees too.

Nothing in that env is app-scoped or seeded by the host, so a script reads
exactly what the process set: a `XDG_CACHE_HOME` in the session is the one the
process exported, not a directory this application resolved.

The teams plugin honors `NU_AGENT_CACHE_HOME` instead. The value is a cache
root — the top of the cache tree, not the application directory. The consumer
joins the plain `nu-agent` application directory to that root, then its own
`teams` subtree. Unset, the env ladder supplies the root: `$env.XDG_CACHE_HOME?`
first, else `$env.HOME | path join .cache`. Both legs end at
`<root>/nu-agent/teams/`. [`[paths].cache_home`](@/docs/user/configuration.md#paths)
does not move this root: the plugin reads the environment, never the config
file.

Build-flavor isolation is not carried: a dev build shares the `nu-agent` teams
tree unless its variable points at a dedicated root outside the app-dir
convention.

Without the override a plain `nu` probe sees no build flavor: it resolves the
plain `nu-agent` tree, the same as a release session. The teams plugin builds
its state root by that rule: the root the env names, then `nu-agent`, then
`teams`.

### The teams tree

The plugin keeps two things under that root:

| Path | Holder | Content |
|---|---|---|
| `<root>/nu-agent/teams/<session>:<pane>.json` | the state file, one per pane | the persona last seen and the active team record |
| `<root>/nu-agent/teams/agents/<card-name>.url` | one file per running A2A daemon | the base URL the daemon listens on, and one trailing newline |

The A2A command writes its URL file when its server is up, so the address is
discoverable from the filesystem: `<card-name>` is the daemon's own card name,
the `--name` a spawned member was given or its persona identity. The write
replaces whatever an earlier run left, by writing a temp file and renaming it,
so a reader never sees half a URL. A daemon that cannot resolve a root or write
the file still serves; the file is the only thing missing.

`agent a2a --name probe-check` therefore leaves
`<root>/nu-agent/teams/agents/probe-check.url` holding the address it served,
and that address answers `GET <url>/.well-known/agent-card.json` with the card
while the daemon runs. The file is not removed on exit: it names the address the
last run took.

### Spawn readiness

`team_spawn` commits the team record only once every member answers. Before it
creates any pane, the flow validates the requested persona list against the
session's available personas, and refuses an unknown slug with one sentence
naming the slug and the available personas. After the pane geometry check passes,
the flow polls the roster: it re-reads each member's
URL file, fetches that member's card, and treats HTTP 200 as the one ready
answer. Every other outcome — no file yet, a dead address from an earlier
generation, an error status — keeps the wait running. The poll runs every 500 ms
against a 30-second deadline for the whole roster, not per member.

The Lua backend rides that poll on one shell script: the plugin hands the roster
to one `sh` child through the host's `exec` bridge, which runs the whole loop —
no round sleeps inside the plugin. Each probe is a `curl` request for the
member's card, capped at 2 seconds, so `curl` is a dependency of the Lua teams
plugin: where the `PATH` carries no `curl`, the poll child fails and the flow
reports that failure.

On the deadline the spawn abandons the workspace it created and fails with one
sentence naming the members that never answered. The team record is not written,
so `/team` still reports no active team and a retry starts clean.

The wait holds the `team_spawn` call open for as long as the roster takes to come
up. A `[plugins]` `exec_timeout` bounds lifecycle handlers only, so it does not
cut the wait short.

### The team command

The teams plugin declares one command, `/team`. A bare `/team` reports: the
active team, the personas a spawn launches when the request names none, and the
personas the session can have. The report changes nothing, so it never refuses.

`/team <objective>` spawns a team. The objective does not travel as written: the
model passes a summary of it as the spawn's label, at most 24 characters, and the
flow folds that label into the team name — lowercase, every character outside
a-z and the digits replaced by a hyphen, hyphen runs collapsed, edge hyphens
trimmed, at most 40 characters. A label that folds away is refused before any pane is
created. The spawn launches one pane per member in a new multiplexer tab, so a
session with no supported multiplexer is refused too. The tab lands in the workspace
the calling pane runs in, never in the workspace the UI focus sits on: a tab that
lands elsewhere is abandoned and the spawn fails naming both workspaces. When the
request names the member personas, that list is passed as written; when it names
none, the default list spawns: `developer`, `researcher`, and `reviewer`. The
orchestrator leads the team and is never a member.

`/team dismiss` closes the team's tab and clears the active team from the pane's
state file, keeping the persona and model it recorded for the pane. The close is
best-effort on both multiplexers: a herdr tab or a rex window that is already gone
is nothing to close, and the cached team record clears anyway.

Every verb that mutates needs an orchestrator session with an A2A transport.
Outside one the command refuses with one sentence saying which of the two is
missing. A pane that already leads a team refuses a second spawn with one
sentence pointing at `/team dismiss`, and a mutation in a pane with no active
team refuses with one sentence saying so.

### Growing and shrinking a team

`/team add <persona>` adds one member to the live team. The flow settles the
persona before it touches the multiplexer: a slug the session does not have is
refused with one sentence naming the slug and the available personas, and no pane
is created. The new pane splits the team's last pane, then every width is
rebalanced back to equal, one cell of slack. The new member answers its
card inside the same 30-second deadline a spawn uses, and the deadline names the
member that never answered. A failure after the split takes the new pane back,
best-effort, and removes that member's URL file, so the team record never names a
member the tab cannot reach. Both multiplexers carry the split, resize and close
verbs: in herdr the new pane is a `pane split` and the widths are evened out with
`pane resize`; in rex the new block is a `split` and the splits are evened out
through the server's `session.resize_pane`.

`/team remove <member-name>` removes one member from the live team. The flow
closes that member's pane best-effort, prunes the member's URL file so no address
outlives its daemon, rebalances the surviving panes to equal widths, then commits
the record without the member. A name the record does not hold is refused with
one sentence naming the members it does hold. The last remaining member is never
removed: the flow refuses with one sentence pointing at `/team dismiss`. Removal
drives the same close and resize verbs on both multiplexers: a herdr `pane close`
or a rex `block close`, then the rebalance.

Both flows act on the active team in the caller's pane, and refuse in one
sentence when that pane has none. The member names are the ones `/team status`
reports for the active team: the team name, a hyphen, then the persona, with an
ordinal suffix on the second and later member of one persona.

## Failure behavior

| Failure | Result |
|---|---|
| A subdirectory holds no entry script | It is not a plugin; discovery skips it silently. |
| The plugin directory does not exist | The session loads no plugins. |
| The plugin's entry script cannot be read or parsed | The plugin is logged and skipped; the remaining plugins load. |
| A Lua script never calls `plugin_manifest` | The plugin is logged and skipped. |
| The manifest is not a record, or a field is missing or wrong-typed | The plugin is skipped. |
| A capability name matches no variant, or repeats | The plugin is skipped. |
| A declared capability, tool or preview names no handler the script defines | The plugin is skipped. |
| A declared tool name is empty | The plugin is skipped. |
| A script calls `os.exit` | The call fails with the host's refusal; a script that calls it while it declares fails the load, and the process outlives both. |
| A tool call fails | The result is the failure record the call raised: the model reads its message, and the turn continues. |
| A spawned member's card never answers | The spawn abandons the workspace and fails, naming the members that never answered. |
| A spawn names a persona the session does not have | The spawn refuses with one sentence naming the slug and the available personas, before it creates any pane. |
| An added member's card never answers | The add fails naming the member that never answered inside the 30-second deadline, and takes back the new pane and its URL file. |
| An add names a persona the session does not have | The add refuses with one sentence naming the slug and the available personas, before it creates any pane. |
| A removal names a member the team does not hold | The removal refuses with one sentence naming the members the team does hold. |
| A removal names the last member | The removal refuses with one sentence pointing at `/team dismiss`. |
| An `on_prompt` handler fails | The handler is logged and skipped; the turn continues. |
| A lifecycle handler fails, or runs past `exec_timeout` | The handler is logged and the next one runs; the turn and the session continue. |

The load contract is fail-open per plugin: the host logs a plugin it cannot load
and installs the rest. `PluginHost::load`
(`crates/agnt-runtime/src/plugin/loader/lifecycle.rs`) is the one place that decides it.

The deadline that bounds one handler is `exec_timeout` in the `[plugins]` table,
in milliseconds; unset, it is `10000` (ten seconds). See
[`[plugins]`](@/docs/user/configuration.md#plugins) for the key.

## Worked example

Create the script at `{config dir}/plugins/greeter/mod.nu` in a Nushell build, or
at `{config dir}/plugins/greeter/init.lua` in a Lua build:

```nu
# A plugin with one tool and one shutdown notification.

def plugin_manifest [] {
    {
        name: "greeter"
        version: "0.1.0"
        capabilities: ["on_agent_stopped"]
        tools: [
            {
                name: "greet"
                description: "Greet one person by name."
                parameters: {
                    type: "object"
                    properties: {
                        name: { type: "string" description: "The name to greet." }
                    }
                    required: ["name"]
                }
            }
        ]
    }
}

# The body of the declared `greet` tool. The parameter name is the property
# name the model fills.
def greet [name: string] {
    $"hello, ($name)!"
}

# The session's last call. `cwd` is the session working directory.
def on_agent_stopped [context] {
    log info $"greeter stopped in ($context.cwd)"
}
```

The same plugin as a Lua script:

```lua
-- A plugin with one tool and one shutdown notification.

plugin_manifest({
    name = "greeter",
    version = "0.1.0",
    capabilities = { "on_agent_stopped" },
    tools = {
        {
            name = "greet",
            description = "Greet one person by name.",
            parameters = {
                type = "object",
                properties = {
                    name = { type = "string", description = "The name to greet." },
                },
                required = { "name" },
            },
        },
    },
})

-- The body of the declared `greet` tool. The parameter is the one property the
-- model fills.
function greet(name)
    return "hello, " .. name .. "!"
end

-- The session's last call. `cwd` is the session working directory.
function on_agent_stopped(context)
    log.info("greeter stopped in " .. context.cwd)
end
```

Nothing goes in `config.toml`: the host discovers the directory. To keep the
plugin directory elsewhere, name it:

```toml
[plugins]
path = "/srv/nu-agent/plugins"   # a relative value joins the config directory
```

Start a session. In the `tui` mode the first frame paints while the host loads
the plugins, and the `/plugins` panel lists each plugin the directory declares
with the state `loading` until the load resolves it. A prompt submitted while
the load runs waits for it: the turn starts once the host has installed the
plugins, so the model sees the same tools the awaited load gives it. The wait
is bounded: 30 seconds after the first prompt the session says the plugins are
still loading and runs that prompt without the plugins that have not landed. The
other modes — `tty` and a one-shot prompt — wait for the load before their first
turn. The model then
sees a `greet` tool beside the builtin tools, and the model can call it with
`{"name": "Ada"}`, which answers `hello, Ada!`. When the session ends, the host
delivers `on_agent_stopped` and the instance log file gains the line
`greeter stopped in <cwd>`.

## Migration from `mod.nu` to `init.lua`

A build with the Lua backend loads `init.lua` from each plugin directory. To move
a plugin to that build, rename the script and translate each part of it:

| Nushell plugin | Lua plugin |
|---|---|
| `mod.nu`, the entry script at the plugin directory's root | `init.lua`, the entry script at the plugin directory's root |
| a `def plugin_manifest [] { ... }` command that returns the record | one `plugin_manifest({ ... })` call in the script |
| the body of a tool as its own command: `def greet [name: string] { ... }` | the body of a tool as the global function of the tool's name: `function greet(name) ... end` |
| a hyphenated tool or command name as its own `def`: `def plugin-scribble [] { ... }` | `_G["plugin-scribble"] = function() ... end` |
| a handler as `def on_prompt [context] { ... }` | a global function of the same name: `function on_prompt(context) ... end` |
| a tool's arguments, bound by parameter name | a tool's arguments, bound positionally in the alphabetical order of their names |
| the `log`, `agent-config` and `exec` host commands | the `log`, `ui`, `config` and `exec` host bridges |
| `use helpers.nu *` to load a sibling file | `require("helpers")` to load `helpers.lua` beside `init.lua` |

Four points to settle while the script moves:

- Handler names do not change. `on_prompt` stays `on_prompt`, and every lifecycle
  handler keeps its capability's wire name. The one difference is the argument:
  a Nushell handler takes named parameters, and a Lua handler takes the context
  record as one table in its one parameter.
- The positional binding is stated once: a Lua function has no parameter names the
  host can read, so a tool's values arrive in the alphabetical order of their
  names. Declare the parameters in that order, or the values land in the wrong
  ones.
- Every empty table becomes an empty list. Declare `capabilities = {}` where the
  Nushell script declared `capabilities: []`, and read a nested `properties = {}`
  back as `[]`.
- `os.exit` is refused in a Lua plugin: the call fails with `the plugin may not
  exit the host` and the process outlives it.

### What the Lua backend does not carry

A Nushell plugin keeps these four faces, and each needs another form in Lua:

| Nushell face | Under the Lua backend |
|---|---|
| the Nushell command surface: `open`, `where`, `each`, `from json`, `http get`, `^binary` | the Lua standard library and the four host bridges; `exec` runs a command line |
| the Nushell pipeline and its pipe operator | Lua expression composition |
| `use` of a sibling `.nu` file | `require` of a sibling `.lua` module, resolved from the plugin's `lua/` directory |
| script-closure tools: the script tools the Nushell engine registers | the closure seam answers `script tools are not available for this engine` (`crates/agnt-runtime/src/plugin/lua/engine.rs`) |

A plugin's declared tools, commands, prompt filter and lifecycle handlers all
remain: they ride the declaration face, which both backends share.

# Plugin journey fixtures

These files are test data. They are the executable contract for the plugin
host: every scenario config names the plugin directory that `test/plugin/journey.rs`
drives through a real `AgentConversationRuntime`.

## A plugin

A plugin is one directory holding a `mod.nu`. The host discovers every such
subdirectory of the plugin directory, parses each `mod.nu` once at load time,
and calls `plugin_manifest`. That command returns one record:

```nu
def plugin_manifest [] {
    {
        name: "greeter"
        version: "0.1.0"
        capabilities: []
        tools: [
            { name: "greet" description: "..." parameters: { type: "object" } }
        ]
    }
}
```

- `name` and `version` name the plugin. The directory name is incidental: the
  manifest is the declaration.
- `capabilities` lists the wire names of the `PluginCapability` variants the
  plugin declares: `on_prompt` and the past-tense `on_` lifecycle names
  (`on_turn_completed`, `on_agent_started`, `on_agent_stopped`, …). The kernel's
  capability enum is the full list. A tool declares no capability.
- `tools` lists the tools the plugin exposes. Each entry has a `name`, a
  `description` for the model, and a JSON-schema `parameters` record. Each
  declared name is also the command the host calls.

The manifest is data only. The host converts it to a `PluginManifest` and owns
registration; the script owns no display and no registration.

## Handler commands

Each declared capability names one command by convention. The host calls it; a
plugin that declares a capability without the command is a load failure. The
command is the capability's own wire name.

A tool declares no capability, and needs none: the tool's own name is the command
the host calls. A declared tool whose command the script does not define is a load
failure.

| Capability | Command | Returns |
|---|---|---|
| `on_prompt` | `on_prompt` | the augmentation string to compose into the prompt |
| `on_turn_completed` | `on_turn_completed` | anything; its failure fails the turn |
| `on_agent_started` | `on_agent_started` | anything |
| `on_agent_stopped` | `on_agent_stopped` | anything |

The handler context is one record. It always carries `cwd` (the session working
directory); it carries `prompt` for the turn-scoped capabilities (`on_prompt`,
`on_turn_completed`).

When each handler runs:

- `on_agent_started`: when the process publishes `AgentEvent::Started` on the
  agent channel; the observer subscribed to it delivers the record.
- `on_prompt`: before the model call of every turn.
- `on_turn_completed`: when the turn's spine row reaches the session bus, awaited
  under the handler's deadline; a failure is logged and never fails the turn.
- `on_agent_stopped`: when the process publishes `AgentEvent::Shutdown`. The
  surface drains the observer at exit, so a handler has run when the end path
  returns. Nothing drives it from a turn.

## A scenario config

Each `config-<scenario>.toml` is a real `config.toml`. Its `[plugins].path` names
the plugin directory this scenario loads, relative to the config file's own
directory. The scan walks that directory, and every directory holding a `mod.nu`
at its root is one plugin of the scenario; the collected paths are answered in
lexicographic order, so a scenario that needs an order names its plugin
directories accordingly.

`[permissions]` sets `"*" = "allow"`, so a journey tests plugins and not the
permission UI.

## The plugins

Each plugin lives at `plugins/<scenario>/<plugin>/mod.nu`.

| Plugin | Scenario |
|---|---|
| `greeter` | two declared tools (`greet`, `add`) |
| `recall` | one handler that echoes the prompt into its augmentation |
| `refusing-recall` | one handler that always fails (fail-open) |
| `flood` | one handler whose augmentation fills the budget |
| `late-recall` | one handler discovered after the flood (must never run) |
| `farewell` | one handler on shutdown, and nothing else |
| `journal` | agent start, turn complete and agent stop write journal files |
| `failing-journal` | a turn-complete handler that always fails |
| `sheller` | a tool that shells out through the host `exec` Decl |
| `config-reader` | a handler that reads the resolved config through `agent-config` (the host bridge test) |
| `team` | one declared command (`team`) naming its own tool, and no handler |
| `mermaid` | one tool that declares a `preview` command, which renders its content |
| `broken` | a plugin whose `mod.nu` cannot parse |

## The shell-out bridge name

nushell's parser reserves `run` as a keyword, so the host's shell-out Decl is
named `exec` and a plugin calls `exec <command line>`. A plain
`nu --ide-check` therefore lints a shelling-out plugin clean.

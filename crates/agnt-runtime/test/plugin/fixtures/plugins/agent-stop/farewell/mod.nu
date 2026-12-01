# A plugin that records its own shutdown. The surface ends the session by
# calling the host's shutdown, which awaits `on_agent_stopped`.

def plugin_manifest [] {
    {
        name: "farewell"
        version: "0.1.0"
        capabilities: ["on_agent_stopped"]
        tools: []
    }
}

def on_agent_stopped [context] {
    "stopped" | save --force ($context.cwd | path join "agent-stop.txt")
}

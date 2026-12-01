# A plugin that writes a durable journal: a marker on agent start, the turn's
# prompt on turn completion, and a marker on agent stop. Every handler receives
# the turn context, whose `cwd` is the session's working directory.

def plugin_manifest [] {
    {
        name: "journal"
        version: "0.1.0"
        capabilities: ["on_agent_started" "on_turn_completed" "on_agent_stopped"]
        tools: []
    }
}

def on_agent_started [context] {
    "started" | save --force ($context.cwd | path join "agent-start.txt")
}

def on_turn_completed [context] {
    $context.prompt | save --force ($context.cwd | path join "turn-complete.txt")
}

def on_agent_stopped [context] {
    "stopped" | save --force ($context.cwd | path join "agent-stop.txt")
}

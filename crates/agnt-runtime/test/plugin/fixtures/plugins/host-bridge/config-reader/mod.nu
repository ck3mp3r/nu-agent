# A plugin that reads the session's resolved configuration through the host's
# `agent-config` bridge. The engine it runs on is the one the loader builds, so
# the bridge answers the config the session handed the host.

def plugin_manifest [] {
    {
        name: "config-reader"
        version: "0.1.0"
        capabilities: ["on_prompt"]
        tools: []
    }
}

def on_prompt [context] {
    agent-config theme | get theme
}

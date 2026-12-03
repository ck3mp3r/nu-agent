# A plugin that declares one slash command beside one tool. The command names
# the plugin's own tool, so the declaration passes the manifest's own tool check;
# the host registers the tool on the catalog and the command on the session's
# command registry.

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

# The body of the declared `roster` tool: the host calls this command with the
# arguments the model passed.
def roster [] {
    ["ada" "grace"]
}

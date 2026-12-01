# A plugin that declares two tools. The host parses `plugin_manifest` once at
# load time and registers one tool per declared entry.

def plugin_manifest [] {
    {
        name: "greeter"
        version: "0.1.0"
        capabilities: ["tool"]
        tools: [
            {
                name: "greet"
                description: "Greet someone by name."
                parameters: {
                    type: "object"
                    properties: {
                        name: {
                            type: "string"
                            description: "The name to greet."
                        }
                    }
                    required: ["name"]
                }
            }
            {
                name: "add"
                description: "Add two integers."
                parameters: {
                    type: "object"
                    properties: {
                        x: { type: "integer" }
                        y: { type: "integer" }
                    }
                    required: ["x" "y"]
                }
            }
        ]
    }
}

# The body of the declared `greet` tool: the host calls this command with the
# arguments the model passed.
def greet [name: string] {
    $"hello, ($name)!"
}

# The body of the declared `add` tool.
def add [x: int, y: int] {
    $x + $y
}

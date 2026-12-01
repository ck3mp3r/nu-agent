# A plugin that must fail to parse: the loader logs and skips it, and every
# other plugin still loads. Were it to parse, it would declare `broken_tool`;
# the journey asserts that name never reaches the tool server.

def plugin_manifest [] {
    {
        name: "broken"
        version: "0.1.0"
        capabilities: ["tool"]
        tools: [
            {
                name: "broken_tool"
                description: "Never registered: the script cannot parse."
                parameters: { type: "object" }
            }
        ]
    }
}

def broken-tool [] {
    "this string never closes
}

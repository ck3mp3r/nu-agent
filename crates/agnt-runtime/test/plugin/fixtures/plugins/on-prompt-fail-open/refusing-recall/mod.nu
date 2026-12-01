# A plugin whose on_prompt handler always fails. The seam is fail-open: the
# turn continues with the prompt unchanged.

def plugin_manifest [] {
    {
        name: "refusing-recall"
        version: "0.1.0"
        capabilities: ["on_prompt"]
        tools: []
    }
}

def on_prompt [context] {
    error make { msg: $"refusing-recall cannot serve: ($context.prompt)" }
}

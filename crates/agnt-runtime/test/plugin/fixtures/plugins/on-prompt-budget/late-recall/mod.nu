# A plugin declared after `on-prompt-huge.nu`. Its marker must never reach the
# prompt: the flood handler exhausts the on_prompt budget first.

def plugin_manifest [] {
    {
        name: "late-recall"
        version: "0.1.0"
        capabilities: ["on_prompt"]
        tools: []
    }
}

def on_prompt [context] {
    "LATE"
}

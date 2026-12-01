# A plugin that augments every incoming prompt. `on_prompt` receives the turn
# context record and returns the augmentation the host composes into the
# prompt.

def plugin_manifest [] {
    {
        name: "recall"
        version: "0.1.0"
        capabilities: ["on_prompt"]
        tools: []
    }
}

def on_prompt [context] {
    $"RECALL[($context.prompt)]: the user prefers tea"
}

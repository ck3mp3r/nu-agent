# A plugin whose augmentation is far larger than the on_prompt budget. It is
# declared before `on-prompt-late.nu`, so filling the budget with this handler
# must stop the late handler from running at all.

def plugin_manifest [] {
    {
        name: "flood"
        version: "0.1.0"
        capabilities: ["on_prompt"]
        tools: []
    }
}

def on_prompt [context] {
    let padding = ("x" | fill -w 100000)
    $"HUGE-START($padding)HUGE-END"
}

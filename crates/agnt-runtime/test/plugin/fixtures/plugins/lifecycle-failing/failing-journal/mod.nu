# A plugin whose turn-complete write always fails. The seam awaits the handler
# and surfaces the failure on the turn, rather than logging and dropping it.

def plugin_manifest [] {
    {
        name: "failing-journal"
        version: "0.1.0"
        capabilities: ["on_turn_completed"]
        tools: []
    }
}

def on_turn_completed [context] {
    error make { msg: $"failing-journal could not record: ($context.prompt)" }
}

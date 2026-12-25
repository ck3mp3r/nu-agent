-- A plugin that augments every incoming prompt. `on_prompt` receives the turn
-- context record and returns the augmentation the host composes into the prompt.
-- The Lua twin of the `mod.nu` beside it.

plugin_manifest({
    name = "recall",
    version = "0.1.0",
    capabilities = { "on_prompt" },
    tools = {},
})

function on_prompt(context)
    return "RECALL[" .. context.prompt .. "]: the user prefers tea"
end

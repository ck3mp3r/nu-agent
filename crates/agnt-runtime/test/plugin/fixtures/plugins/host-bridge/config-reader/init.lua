-- A plugin that reads the session's resolved configuration through the host's
-- `config` bridge. The engine it runs on is the one the loader builds, so the
-- bridge answers the config the session handed the host. The Lua twin of the
-- `mod.nu` beside it.

plugin_manifest({
    name = "config-reader",
    version = "0.1.0",
    capabilities = { "on_prompt" },
    tools = {},
})

function on_prompt(context)
    return config.get("theme").theme
end

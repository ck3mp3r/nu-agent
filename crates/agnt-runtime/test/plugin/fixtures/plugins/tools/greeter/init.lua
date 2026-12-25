-- A plugin that declares two tools. The host runs the script once at load time,
-- collects the table `plugin_manifest` was called with, and registers one tool
-- per declared entry. The Lua twin of the `mod.nu` beside it.

plugin_manifest({
    name = "greeter",
    version = "0.1.0",
    capabilities = {},
    tools = {
        {
            name = "greet",
            description = "Greet someone by name.",
            parameters = {
                type = "object",
                properties = {
                    name = {
                        type = "string",
                        description = "The name to greet.",
                    },
                },
                required = { "name" },
            },
        },
        {
            name = "add",
            description = "Add two integers.",
            parameters = {
                type = "object",
                properties = {
                    x = { type = "integer" },
                    y = { type = "integer" },
                },
                required = { "x", "y" },
            },
        },
    },
})

-- The body of the declared `greet` tool: the host calls this function with the
-- arguments the model passed.
function greet(name)
    return "hello, " .. name .. "!"
end

-- The body of the declared `add` tool.
function add(x, y)
    return x + y
end

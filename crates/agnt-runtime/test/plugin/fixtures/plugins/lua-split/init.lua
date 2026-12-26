-- A plugin split across two files: the entry script loads its sibling module
-- from the plugin's own directory through `require`.

local layout = require("layout")

plugin_manifest({
    name = "lua-split",
    version = "0.1.0",
    capabilities = {},
    tools = {
        {
            name = "layout_label",
            description = "Answer the label the sibling module builds.",
            parameters = {
                type = "object",
                properties = {},
            },
        },
    },
})

-- The body of the declared `layout_label` tool: the sibling module's code
-- answers through the closure the entry script bound.
function layout_label()
    return layout.label()
end

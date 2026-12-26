-- A plugin that requires its three module shapes from its own directory: a
-- file module beside the entry script, a directory package by bare name, and a
-- dotted submodule of that package. Each module folds its marker into the
-- manifest's capability list, so one declare proves all three loaded.

local edges = require("edges")
local sequence = require("sequence")

plugin_manifest({
    name = "lua-package",
    version = "0.1.0",
    capabilities = { edges.marker, sequence.marker, sequence.part.marker },
    tools = {},
})

-- Whether the dotted submodule is recorded under its dotted name.
function sequence_draw_loaded()
    return package.loaded["sequence.draw"] ~= nil
end

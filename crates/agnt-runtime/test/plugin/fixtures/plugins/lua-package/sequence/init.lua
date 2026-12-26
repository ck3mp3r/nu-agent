-- The directory package: its entry is `sequence/init.lua`, and it requires
-- its dotted submodule `sequence.draw` from `sequence/draw.lua`.

local draw = require("sequence.draw")

return {
    marker = "dir",
    part = draw,
}

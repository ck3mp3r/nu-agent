-- The block family: the package entry, the block parse and its card.

local block_parse = require("block.parse")
local block_draw = require("block.draw")

return {
    parse_block = block_parse.parse_block,
    render_block = block_draw.render_block,
}

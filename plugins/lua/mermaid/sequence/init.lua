-- The sequence family: the directory package entry, reached by `require("sequence")`.

local seq_parse = require("sequence.parse")
local seq_draw = require("sequence.draw")

return {
    parse_sequence = seq_parse.parse_sequence,
    render_sequence = seq_draw.render_sequence,
}

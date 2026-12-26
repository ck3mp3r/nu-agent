-- The class family: the package entry, the class parse and its card.

local class_parse = require("class.parse")
local class_draw = require("class.draw")

return {
    parse_class = class_parse.parse_class,
    render_class = class_draw.render_class,
}

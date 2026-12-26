-- The block card: the box grid and connectors `render_block` draws.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local ladder = require("ladder")
local block_parse = require("block.parse")

-- The cells every two boxes of a grid keep between them.
local BLOCK_GAP = 2

-- The longest label or composite title a scope tree carries.
local function block_longest(items)
    local longest = 0
    for _, item in ipairs(items) do
        if item.kind == "block" then
            longest = math.max(longest, core.cell_length(item.label))
        elseif item.kind == "composite" then
            longest = math.max(longest, core.cell_length(item.title), block_longest(item.items))
        end
    end
    return longest
end

-- How wide the bands one box spans are: the bands themselves and the gutter
-- between them.
local function block_span_width(bands, col, span)
    local held = 0
    for at = 0, span - 1 do
        held = held + bands[col + at + 1]
    end
    return held + BLOCK_GAP * (span - 1)
end

-- The x each column band starts at: every band carries its own width and the
-- gutter after it.
local function block_band_xs(bands)
    local xs = {}
    local at = 0
    for index, wide in ipairs(bands) do
        xs[index] = at
        at = at + wide + BLOCK_GAP
    end
    return xs
end

-- One scope's grid drawn: the bands its items fill, every box and composite
-- painted at its band, every connector drawn between them, and the rows
-- answered as text lines with the trailing blanks dropped. The bands run only
-- as far as the last one an item holds, so a `columns` line wider than the
-- block uses costs no allocation.
local block_scope_draw

-- The width a box, a `space` or a composite takes: the label its bracket names
-- and the two walls around it, a composite the wider of its own children and
-- its title.
local function block_item_shape(item, cut)
    if item.kind == "composite" then
        local inner = block_scope_draw(item.items, item.edges, cut)
        local title = core.label_cut(item.title, cut)
        local inner_width = 0
        for _, row in ipairs(inner) do
            inner_width = math.max(inner_width, core.cell_length(row))
        end
        local wide = math.max(inner_width + 4, core.cell_length(title) + 5)
        local tall = math.max(#inner + 2, 3)
        return { wide = wide, tall = tall, lines = inner, title = title }
    end
    if item.kind == "space" then
        return { wide = 3, tall = 3, lines = {}, title = "" }
    end
    local label = core.label_cut(item.label, cut)
    local wide = math.max(5, core.cell_length(label) + 4 + draw_box.flow_shape_extra(item.shape))
    return { wide = wide, tall = 3, lines = {}, title = label }
end

-- A composite's walls: its top and bottom border, its two sides, and the title
-- the top border carries, the way the flowchart's container walls draw them.
local function block_wall(grid, x, y, wide, tall, title, full)
    local out = grid
    for at = 1, wide - 2 do
        out = draw_mod.grid_put(out, x + at, y, "─")
        out = draw_mod.grid_put(out, x + at, y + tall - 1, "─")
    end
    for at = 1, tall - 2 do
        out = draw_mod.grid_put(out, x, y + at, "│")
        out = draw_mod.grid_put(out, x + wide - 1, y + at, "│")
    end
    out = draw_mod.grid_put(out, x, y, "┌")
    out = draw_mod.grid_put(out, x + wide - 1, y, "┐")
    out = draw_mod.grid_put(out, x, y + tall - 1, "└")
    out = draw_mod.grid_put(out, x + wide - 1, y + tall - 1, "┘")
    if title ~= "" then
        out = draw_mod.flow_text(out, " " .. title .. " ", x + 2, y, false, full)
    end
    return out
end

-- The one-bend elbow between two boxes that share neither a row nor a column:
-- the run leaves its source box's border at the box centre, drops (or climbs)
-- to the gap row beside the target box, turns there and runs across to the
-- target's centre, where the head lands on the target's border.
local function block_elbow(grid, from, to, sx, tx)
    local out = grid
    local down = to.item.row > from.item.row
    local right = tx > sx
    local lo = math.min(sx, tx) + 1
    local hi = math.max(sx, tx) - 1
    local turn = to.y + 3
    if down then
        turn = to.y - 1
        out = draw_mod.grid_put(out, sx, from.y + 2, "┬")
        for at = from.y + 3, turn - 1 do
            out = draw_mod.grid_put(out, sx, at, "│")
        end
        out = draw_mod.grid_put(out, sx, turn, right and "└" or "┘")
    else
        out = draw_mod.grid_put(out, sx, from.y, "┴")
        for at = turn + 1, from.y - 1 do
            out = draw_mod.grid_put(out, sx, at, "│")
        end
        out = draw_mod.grid_put(out, sx, turn, right and "┌" or "┐")
    end
    for _, at in ipairs(core.nu_range(lo, hi + 1)) do
        out = draw_mod.grid_put(out, at, turn, "─")
    end
    return draw_mod.grid_put(out, tx, turn, down and "▼" or "▲")
end

-- One connector drawn: a straight run between the two boxes, its head at the
-- end the edge names. Boxes that share a row join across the gutter between
-- them; boxes that share their centre join down the rows between them; boxes
-- that share neither join by the elbow.
local function block_connect(grid, placed, edge)
    local from, to = nil, nil
    for _, one in ipairs(placed) do
        if one.item.id == edge.from then
            from = from or one
        end
        if one.item.id == edge.to then
            to = to or one
        end
    end
    if from == nil or to == nil then
        return grid
    end
    if from.x == to.x and from.y == to.y then
        return grid
    end
    local from_row = from.item.row
    local to_row = to.item.row
    local out = grid
    if from_row == to_row then
        local y = from.y + 1
        local left, right = from, to
        if from.x > to.x then
            left, right = to, from
        end
        local start = left.x + left.wide
        local stop = right.x - 1
        if start > stop then
            return out
        end
        for _, at in ipairs(core.nu_range(start, stop + 1)) do
            local aimed = "─"
            if edge.to == right.item.id then
                if at == stop then
                    aimed = "▶"
                end
            elseif at == start then
                aimed = "◀"
            end
            out = draw_mod.grid_put(out, at, y, aimed)
        end
        return out
    end
    local upper, lower = from, to
    if from_row > to_row then
        upper, lower = to, from
    end
    local x = draw_box.flow_center(upper.x, upper.wide)
    local ahead = draw_box.flow_center(to.x, to.wide)
    local mine = draw_box.flow_center(from.x, from.wide)
    if mine ~= ahead then
        return block_elbow(grid, from, to, mine, ahead)
    end
    local top = upper.y + 2
    local bottom = lower.y
    out = draw_mod.grid_put(out, x, top, "┬")
    for at = top + 1, bottom - 1 do
        out = draw_mod.grid_put(out, x, at, "│")
    end
    if edge.to == lower.item.id then
        return draw_mod.grid_put(out, x, bottom - 1, "▼")
    end
    return draw_mod.grid_put(out, x, top + 1, "▲")
end

block_scope_draw = function(items, edges, cut)
    if #items == 0 then
        return {}
    end
    local shapes, naturals, heights = {}, {}, {}
    for index, item in ipairs(items) do
        local shape = block_item_shape(item, cut)
        shapes[index] = shape
        naturals[index] = shape.wide
        heights[index] = shape.tall
    end
    local used = 1
    for _, item in ipairs(items) do
        used = math.max(used, item.col + item.span)
    end
    local bands = {}
    for index = 1, used do
        bands[index] = 0
    end
    for index, item in ipairs(items) do
        if item.span == 1 then
            bands[item.col + 1] = math.max(bands[item.col + 1], naturals[index])
        end
    end
    for index, item in ipairs(items) do
        local span = item.span
        if span > 1 then
            local have = block_span_width(bands, item.col, span)
            local need = naturals[index] - have
            if need > 0 then
                bands[item.col + span] = bands[item.col + span] + need
            end
        end
    end
    local widths = {}
    for index, item in ipairs(items) do
        widths[index] = math.max(naturals[index], block_span_width(bands, item.col, item.span))
    end
    local xs = block_band_xs(bands)
    local grid_width = 1
    for index, item in ipairs(items) do
        grid_width = math.max(grid_width, xs[item.col + 1] + widths[index])
    end
    local row_count = 1
    for _, item in ipairs(items) do
        row_count = math.max(row_count, item.row + 1)
    end
    local tops = {}
    local at = 0
    for row = 0, row_count - 1 do
        local tall = 0
        for index, item in ipairs(items) do
            if item.row == row then
                tall = math.max(tall, heights[index])
            end
        end
        tops[#tops + 1] = at
        at = at + tall + 1
    end
    local grid_height = 1
    if at > 1 then
        grid_height = at - 1
    end
    local placed = {}
    for index, item in ipairs(items) do
        placed[index] = {
            item = item,
            x = xs[item.col + 1],
            y = tops[item.row + 1],
            wide = widths[index],
            tall = heights[index],
            shape = shapes[index],
        }
    end
    local grid = draw_mod.grid_new(grid_height, grid_width)
    for _, part in ipairs(placed) do
        local item = part.item
        local shape = part.shape
        if item.kind == "block" then
            grid = draw_box.flow_box(
                grid, part.x, part.y, part.wide, shape.title, item.shape, false, grid_width
            )
        elseif item.kind == "composite" then
            grid = block_wall(
                grid, part.x, part.y, part.wide, part.tall, shape.title, grid_width
            )
            local line_at = part.y + 1
            for _, line in ipairs(shape.lines) do
                grid = draw_mod.flow_text(grid, line, part.x + 2, line_at, false, grid_width)
                line_at = line_at + 1
            end
        end
    end
    for _, edge in ipairs(edges) do
        grid = block_connect(grid, placed, edge)
    end
    local out = {}
    for index, row in ipairs(grid) do
        out[index] = core.trim_right(table.concat(row))
    end
    return out
end

-- The card for a block block: the grid its `columns` line names, its labels cut
-- to the budget the card's width can keep, and the verbatim source for a block
-- this renderer does not accept — the parse throws at the line it rejects.
local function render_block(content, width)
    local ok, parsed = pcall(block_parse.parse_block, content)
    if not ok then
        return core.fallback_card(content, width)
    end
    local items = parsed.items
    local edges = parsed.edges
    local cut = block_longest(items)
    local lines = block_scope_draw(items, edges, cut)
    while not ladder.flow_rows_fit(lines, width) and cut > 1 do
        cut = cut - 1
        lines = block_scope_draw(items, edges, cut)
    end
    local out = {}
    for index, row in ipairs(lines) do
        out[index] = ladder.flow_line_fit(row, width)
    end
    return table.concat(out, "\n")
end

return {
    render_block = render_block,
}

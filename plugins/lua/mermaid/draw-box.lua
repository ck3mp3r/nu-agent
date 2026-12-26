-- Draw boxes: rails, end glyphs, shapes and boxes.

local core = require("core")
local draw_mod = require("draw")

-- The arms a rail's cell carries, laid over whatever an earlier rail reserved
-- there: two rails meeting in one cell draw one junction, instead of the later
-- erasing the earlier and leaving a line that ends nowhere. A cell a solid rail
-- holds stays solid for every rail that meets it there, and a cell a thick rail
-- holds draws the double-line family.
local function rail_own(owned, at, row, l, r, u, d, dashed, thick)
    for _, cell in ipairs(owned) do
        if cell.at == at and cell.row == row then
            cell.l = cell.l or l
            cell.r = cell.r or r
            cell.u = cell.u or u
            cell.d = cell.d or d
            cell.solid = cell.solid or (not dashed)
            cell.thick = cell.thick or (thick == true)
            return owned
        end
    end
    owned[#owned + 1] = {
        at = at,
        row = row,
        l = l,
        r = r,
        u = u,
        d = d,
        solid = not dashed,
        thick = thick == true,
    }
    return owned
end

-- The glyph the arms reserved at a cell draw: every arm recorded there, joined,
-- in the style the rails holding the cell give it.
local function rail_glyph(owned, at, row)
    for _, cell in ipairs(owned) do
        if cell.at == at and cell.row == row then
            return draw_mod.flow_styled(cell)
        end
    end
    return ""
end

-- One end of an edge put into the grid: the head glyph at (x, y) and the tail
-- cell one step along the run where the end is a composed pair. An end naming no
-- glyph draws the run's own line there, in its style.
local function flow_end_put(grid, x, y, kind, arrow, dx, dy, flip, full, dashed, thick)
    local glyph = draw_mod.flow_end_glyph(kind, arrow)
    if glyph == "" then
        local run = "─"
        if arrow == "▼" or arrow == "▲" then
            run = "│"
        end
        return draw_mod.flow_run_put(grid, x, y, run, dashed, flip, full, thick)
    end
    local out = draw_mod.flow_put(grid, x, y, glyph, flip, full)
    local tail = draw_mod.flow_end_tail(kind, arrow)
    if tail == "" then
        return out
    end
    return draw_mod.flow_put(out, x + dx, y + dy, tail, flip, full)
end

-- The depth the walkers keep between two bands: the gutter a caller asks for,
-- never shallower than the landed `draw_mod.FLOW_GUTTER` two cells.
local function flow_channel_depth(gutter)
    if gutter > draw_mod.FLOW_GUTTER then
        return gutter
    end
    return draw_mod.FLOW_GUTTER
end

-- The run down a channel past the elbow row to the head row, a cell in each
-- arrow's own style. At the landed depth of two the two rows stand together and
-- nothing is put.
local function flow_channel_run(grid, arrows, elbow, head_row, full)
    local out = grid
    for _, arrow in ipairs(arrows) do
        for row = elbow + 1, head_row - 1 do
            out = draw_mod.flow_run_put(out, arrow.at, row, "│", arrow.dashed, false, full, arrow.thick)
        end
    end
    return out
end

-- The cell a box's arrows leave from: the middle of its width.
local function flow_center(left, span)
    return left + math.floor((span - 1) / 2)
end

-- The border glyphs a node's shape draws: its four corners, the bar it stands
-- inside each wall, and the point it carries in a wall. Every other shape — the
-- square, the round and the curly brackets, and a node no bracket shaped — draws
-- the square box the family has always drawn.
local FLOW_SHAPES = {
    stadium = { top_left = "╭", top_right = "╮", bottom_left = "╰", bottom_right = "╯" },
    cylinder = { top_left = "╭", top_right = "╮", bottom_left = "└", bottom_right = "┘" },
    subroutine = { top_left = "┌", top_right = "┐", bottom_left = "└", bottom_right = "┘", bar = "│" },
    hexagon = { top_left = "╱", top_right = "╲", bottom_left = "╲", bottom_right = "╱" },
    ["parallelogram-r"] = { top_left = "╱", top_right = "╱", bottom_left = "╱", bottom_right = "╱" },
    ["parallelogram-l"] = { top_left = "╲", top_right = "╲", bottom_left = "╲", bottom_right = "╲" },
    ["trapezoid-l"] = { top_left = "╱", top_right = "╲", bottom_left = "╰", bottom_right = "╯" },
    ["trapezoid-r"] = { top_left = "╭", top_right = "╮", bottom_left = "╲", bottom_right = "╱" },
    asym = { top_left = "┌", top_right = "┐", bottom_left = "└", bottom_right = "┘", point = "▶" },
}

local FLOW_SHAPE_SQUARE = { top_left = "┌", top_right = "┐", bottom_left = "└", bottom_right = "┘" }

local function flow_shape_glyphs(shape)
    local held = FLOW_SHAPES[shape] or FLOW_SHAPE_SQUARE
    return {
        top_left = held.top_left,
        top_right = held.top_right,
        bottom_left = held.bottom_left,
        bottom_right = held.bottom_right,
        bar = held.bar or "",
        point = held.point or "",
    }
end

-- The cells a shape spends past its label and the two walls: a subroutine stands a
-- bar inside each wall and an asymmetric box carries a point of its own, so each
-- of them is two cells wider than a shape that carries the label alone.
local function flow_shape_extra(shape)
    if shape == "subroutine" or shape == "asym" then
        return 2
    end
    return 0
end

-- One bar: the single double-line run a `<<fork>>` or `<<join>>` annotation draws
-- in place of a box. The row carries no text: a transition meets the run itself,
-- so the layout writes the junction where the line leaves or lands.
local function flow_bar(grid, left, top, span, flip, full)
    local out = grid
    for at = 0, span - 1 do
        out = draw_mod.flow_put(out, left + at, top, "═", flip, full)
    end
    return out
end

-- One box: a top border, the label row, and a bottom border, drawn in the glyph
-- family its shape names. A subroutine stands a bar one cell inside each wall,
-- joined to the borders above and below it, and its label starts one cell further
-- in than the other shapes' does. An asymmetric box carries its shape's point in
-- the label row, one cell inside the right wall.
local function flow_box(grid, left, top, span, label, shape, flip, full)
    local glyphs = flow_shape_glyphs(shape)
    local bar = glyphs.bar
    local last = left + span - 1
    local out = grid
    for at = 1, span - 2 do
        out = draw_mod.flow_put(out, left + at, top, "─", flip, full)
        out = draw_mod.flow_put(out, left + at, top + 2, "─", flip, full)
    end
    out = draw_mod.flow_put(out, left, top, glyphs.top_left, flip, full)
    out = draw_mod.flow_put(out, last, top, glyphs.top_right, flip, full)
    out = draw_mod.flow_put(out, left, top + 1, "│", flip, full)
    out = draw_mod.flow_put(out, last, top + 1, "│", flip, full)
    out = draw_mod.flow_put(out, left, top + 2, glyphs.bottom_left, flip, full)
    out = draw_mod.flow_put(out, last, top + 2, glyphs.bottom_right, flip, full)
    if bar ~= "" then
        for _, at in ipairs({ left + 1, last - 1 }) do
            out = draw_mod.flow_put(out, at, top, "┬", flip, full)
            out = draw_mod.flow_put(out, at, top + 1, bar, flip, full)
            out = draw_mod.flow_put(out, at, top + 2, "┴", flip, full)
        end
    end
    if glyphs.point ~= "" then
        out = draw_mod.flow_put(out, last - 2, top + 1, glyphs.point, flip, full)
    end
    local label_at = left + 2
    if bar ~= "" then
        label_at = left + 3
    end
    return draw_mod.flow_text(out, label, label_at, top + 1, flip, full)
end

-- One box that carries member rows: the title row, then a row per member between
-- the walls, and the bottom border past the last of them. A `text` row draws its
-- text centred between the walls, cut with `…` to what the box holds; a `rule` row
-- draws a full-width divider.
local function flow_rows_box(grid, left, top, span, title, rows, flip, full)
    local glyphs = flow_shape_glyphs("square")
    local last = left + span - 1
    local bottom = top + 2 + #rows
    local budget = math.max(span - 4, 1)
    local out = grid
    for at = 1, span - 2 do
        out = draw_mod.flow_put(out, left + at, top, "─", flip, full)
        out = draw_mod.flow_put(out, left + at, bottom, "─", flip, full)
    end
    for at = 1, bottom - top - 1 do
        out = draw_mod.flow_put(out, left, top + at, "│", flip, full)
        out = draw_mod.flow_put(out, last, top + at, "│", flip, full)
    end
    out = draw_mod.flow_put(out, left, top, glyphs.top_left, flip, full)
    out = draw_mod.flow_put(out, last, top, glyphs.top_right, flip, full)
    out = draw_mod.flow_put(out, left, bottom, glyphs.bottom_left, flip, full)
    out = draw_mod.flow_put(out, last, bottom, glyphs.bottom_right, flip, full)
    local cut_title = core.label_cut(title, budget)
    out = draw_mod.flow_text(out, cut_title, left + 2, top + 1, flip, full)
    local at = top + 1
    for _, row in ipairs(rows) do
        at = at + 1
        local text = core.label_cut(row.text or "", budget)
        if (row.kind or "text") == "rule" then
            for cell = left + 1, last - 1 do
                out = draw_mod.flow_put(out, cell, at, "─", flip, full)
            end
            out = draw_mod.flow_put(out, left, at, "├", flip, full)
            out = draw_mod.flow_put(out, last, at, "┤", flip, full)
        end
        if text ~= "" then
            local room = math.max(span - 2 - core.cell_length(text), 0)
            out = draw_mod.flow_text(out, text, left + 1 + math.floor(room / 2), at, flip, full)
        end
    end
    return out
end

-- The box one plain node draws: the three-row box for a node that carries no
-- member rows, and the rows box for one that does.
local function flow_node_box(grid, left, top, span, label, shape, rows, flip, full)
    if #rows == 0 then
        return flow_box(grid, left, top, span, label, shape, flip, full)
    end
    return flow_rows_box(grid, left, top, span, label, rows, flip, full)
end

-- The width and height of one plain node's box: three rows for a node that
-- carries no member rows, and a row per member past the title row for one that
-- does. The box is as wide as its longest of title and member rows, never
-- narrower than the narrowest box body.
local function flow_node_size(label, shape, rows)
    local extra = flow_shape_extra(shape)
    local longest = core.cell_length(label)
    for _, row in ipairs(rows) do
        local wide = core.cell_length(row.text or "")
        if wide > longest then
            longest = wide
        end
    end
    local span = longest + 2 + extra
    local body = span
    if span <= draw_mod.FLOW_BODY_MIN then
        body = draw_mod.FLOW_BODY_MIN
    end
    local tall = 3
    if #rows > 0 then
        tall = 3 + #rows
    end
    return { wide = body + 2, tall = tall }
end

return {
    rail_own = rail_own,
    rail_glyph = rail_glyph,
    flow_end_put = flow_end_put,
    flow_channel_depth = flow_channel_depth,
    flow_channel_run = flow_channel_run,
    flow_center = flow_center,
    flow_shape_extra = flow_shape_extra,
    flow_bar = flow_bar,
    flow_box = flow_box,
    flow_rows_box = flow_rows_box,
    flow_node_box = flow_node_box,
    flow_node_size = flow_node_size,
}

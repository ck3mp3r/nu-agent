-- Draw primitives: the grid, ink, glyph and run helpers.

local core = require("core")

-- ─── draw ───────────────────────────────────────────────────────────────────

-- The narrowest box body: a one-cell label still reads as a box, not a stub.
local FLOW_BODY_MIN = 3

-- The cells two boxes in a layer keep between them, and the room two columns of a
-- horizontal layout leave by default: the width ladder lowers that floor and a
-- label crossing the gutter may widen it.
local FLOW_GUTTER = 2

-- The cells a bar spans: a state diagram's `<<fork>>` and `<<join>>` annotations
-- draw one row of this width where a box would stand.
local FLOW_BAR_SPAN = 5

-- A blank grid: one row per line, one cell per character column.
local function grid_new(height, width)
    local grid = {}
    for row = 0, height - 1 do
        local cells = {}
        for column = 0, width - 1 do
            cells[column + 1] = " "
        end
        grid[row + 1] = cells
    end
    return grid
end

-- One cell of the grid, at (x, y). A cell past the grid is the crash the Nushell
-- layout takes there too, never a silent widening of the card.
local function grid_put(grid, x, y, ch)
    local row = grid[y + 1]
    if row == nil or x < 0 or x > #row - 1 then
        error(string.format("grid cell out of range: x=%d y=%d", x, y), 0)
    end
    row[x + 1] = ch
    return grid
end

-- A grid's rows and cells, copied: a walk that reads the picture as the boxes and
-- the arrows left it reads a copy, so the rails it draws never move the picture
-- under its own feet.
local function grid_copy(grid)
    local out = {}
    for row_index, row in ipairs(grid) do
        local cells = {}
        for cell_index, cell in ipairs(row) do
            cells[cell_index] = cell
        end
        out[row_index] = cells
    end
    return out
end

-- The cell at (x, y), or `blank` where the grid holds nothing there.
local function grid_at(grid, x, y, blank)
    local row = grid[y + 1]
    if row == nil then
        return blank
    end
    local held = row[x + 1]
    if held == nil then
        return blank
    end
    return held
end

-- A cell of a connector row: the four arms an edge may leave it by, and the style
-- the arms holding it carry. A cell no solid arm touches draws its straight run
-- dashed, a cell any thick arm touches draws the double-line family, and a cell
-- both a thick and a solid arm touch draws thick: thick outranks solid, which
-- outranks dashed.
local function flow_arms_new(size)
    local arms = {}
    for at = 0, size - 1 do
        arms[at + 1] = { l = false, r = false, u = false, d = false, solid = false, thick = false }
    end
    return arms
end

local function flow_arms_set(arms, at, arm, dashed, thick)
    local cell = arms[at + 1]
    if cell == nil then
        error(string.format("connector cell out of range: %d", at), 0)
    end
    cell[arm] = true
    cell.solid = cell.solid or (not dashed)
    cell.thick = cell.thick or (thick == true)
end

-- The line glyph carrying exactly the given arms. `""` answers a cell no edge
-- touches, so an untouched cell keeps its blank.
local function flow_join(cell)
    local l, r, u, d = cell.l, cell.r, cell.u, cell.d
    if l and r then
        if u and d then
            return "┼"
        elseif u then
            return "┴"
        elseif d then
            return "┬"
        end
        return "─"
    elseif l then
        if u and d then
            return "┤"
        elseif u then
            return "┘"
        elseif d then
            return "┐"
        end
        return "─"
    elseif r then
        if u and d then
            return "├"
        elseif u then
            return "└"
        elseif d then
            return "┌"
        end
        return "─"
    elseif u or d then
        return "│"
    end
    return ""
end

-- The double-line form of a glyph: the thick-link family, which maps one-to-one
-- onto the glyphs `flow_join` answers with. A glyph with no double form answers
-- itself.
local FLOW_THICK_GLYPHS = {
    ["─"] = "═",
    ["│"] = "║",
    ["┌"] = "╔",
    ["┐"] = "╗",
    ["└"] = "╚",
    ["┘"] = "╝",
    ["├"] = "╠",
    ["┤"] = "╣",
    ["┬"] = "╦",
    ["┴"] = "╩",
    ["┼"] = "╬",
}

local function flow_thick(ch)
    return FLOW_THICK_GLYPHS[ch] or ch
end

-- The dashed form of a straight run glyph: `┄` across and `┆` down. A corner or a
-- junction has no dashed form — box drawing has no dashed elbow — so it answers
-- the glyph it was given and stays solid.
local FLOW_DASH_GLYPHS = {
    ["─"] = "┄",
    ["│"] = "┆",
}

local function flow_dash(ch)
    return FLOW_DASH_GLYPHS[ch] or ch
end

-- The double-line glyphs, as the list the ink rank holds.
local FLOW_THICK_LIST = {}
for _, glyph in pairs(FLOW_THICK_GLYPHS) do
    FLOW_THICK_LIST[#FLOW_THICK_LIST + 1] = glyph
end

-- The precedence a drawn cell carries: the double-line family outranks a plain
-- line, which outranks a dashed one, and a cell holding no line ranks lowest, so
-- any ink paints it.
local function flow_ink_rank(ch)
    if ch == " " then
        return 0
    end
    if ch == "┄" or ch == "┆" then
        return 1
    end
    if core.holds(FLOW_THICK_LIST, ch) then
        return 3
    end
    return 2
end

-- The glyph a connector cell draws: its arms joined, in the style the arms hold —
-- the double-line family when any thick arm touches the cell, the dashed form when
-- no solid arm does, and the plain glyph otherwise.
local function flow_styled(cell)
    local glyph = flow_join(cell)
    if cell.thick then
        return flow_thick(glyph)
    end
    if cell.solid == nil or cell.solid then
        return glyph
    end
    return flow_dash(glyph)
end

-- The glyph one end of an edge draws: a circle end names `o`, a cross end `x`, a
-- triangle `△`, a filled diamond `◆` and an open one `◇`. A bar and a crow's foot
-- span the run, so their cell reads the axis the arrowhead names: the bar draws
-- `━` across a vertical run and `┃` across a horizontal one, and the foot — a
-- one-cell stand-in for mermaid's three-prong fan — draws `⌄` on a vertical run
-- and `<` on a horizontal one. An end naming no glyph (`none`) answers the empty
-- string — the run's own line reaches the box wall in its place.
local function flow_end_glyph(kind, arrow)
    local upright = arrow == "▼" or arrow == "▲"
    if kind == "none" then
        return ""
    end
    if kind == "circle" then
        return "o"
    end
    if kind == "cross" then
        return "x"
    end
    if kind == "triangle-open" then
        return "△"
    end
    if kind == "diamond-fill" then
        return "◆"
    end
    if kind == "diamond-open" then
        return "◇"
    end
    if kind == "bar" or kind == "bar-bar" or kind == "bar-circle" then
        return upright and "━" or "┃"
    end
    if kind == "foot" or kind == "foot-circle" or kind == "foot-bar" then
        return upright and "⌄" or "<"
    end
    return arrow
end

-- The tail cell of a composed end: the second glyph of the pair, which stands one
-- cell back along the run from the head the box wall carries.
local function flow_end_tail(kind, arrow)
    local upright = arrow == "▼" or arrow == "▲"
    if kind == "bar-bar" or kind == "foot-bar" then
        return upright and "━" or "┃"
    end
    if kind == "bar-circle" or kind == "foot-circle" then
        return "o"
    end
    return ""
end

-- The same cell, seen in the mirror. A layout that flows left to right answers a
-- right-to-left one by flipping where each glyph lands, not by flipping the text.
local FLOW_HFLIP = {
    ["┌"] = "┐", ["┐"] = "┌", ["└"] = "┘", ["┘"] = "└",
    ["╭"] = "╮", ["╮"] = "╭", ["╰"] = "╯", ["╯"] = "╰",
    ["╱"] = "╲", ["╲"] = "╱",
    ["├"] = "┤", ["┤"] = "├",
    ["╔"] = "╗", ["╗"] = "╔", ["╚"] = "╝", ["╝"] = "╚",
    ["╠"] = "╣", ["╣"] = "╠",
    ["▶"] = "◀", ["◀"] = "▶",
    ["<"] = ">", [">"] = "<",
}

local function flow_hflip(ch)
    return FLOW_HFLIP[ch] or ch
end

-- The same cell, seen from below: what turns a top-to-bottom layout into the
-- bottom-to-top one. A curved corner turns with the rest, and the bar junctions
-- swap ends.
local FLOW_VFLIP = {
    ["┌"] = "└", ["└"] = "┌", ["┐"] = "┘", ["┘"] = "┐",
    ["╭"] = "╰", ["╰"] = "╭", ["╮"] = "╯", ["╯"] = "╮",
    ["╱"] = "╲", ["╲"] = "╱",
    ["╔"] = "╚", ["╚"] = "╔", ["╗"] = "╝", ["╝"] = "╗",
    ["▼"] = "▲", ["▲"] = "▼",
    ["⌄"] = "⌃", ["⌃"] = "⌄",
    ["┬"] = "┴", ["┴"] = "┬",
    ["╦"] = "╩", ["╩"] = "╦",
}

local function flow_vflip(ch)
    return FLOW_VFLIP[ch] or ch
end

-- One cell of a horizontal layout, placed and oriented for the direction.
local function flow_put(grid, x, y, ch, flip, full)
    local at = x
    local glyph = ch
    if flip then
        at = full - 1 - x
        glyph = flow_hflip(ch)
    end
    return grid_put(grid, at, y, glyph)
end

-- One cell of a straight run, placed and oriented for the direction: the styled
-- glyph for a dotted or a thick edge, laid over the cell by the shared-cell rule.
-- The run resolves by family, never by the order its edges arrive: an incoming
-- thick edge paints over a plain or a dashed run, a plain edge paints over a
-- dashed one, and no edge paints over a cell the double-line family already
-- holds.
local function flow_run_put(grid, x, y, ch, dashed, flip, full, thick)
    local ink = ch
    if thick then
        ink = flow_thick(ch)
    elseif dashed then
        ink = flow_dash(ch)
    end
    local at = x
    if flip then
        at = full - 1 - x
    end
    local held = grid_at(grid, at, y, " ")
    if flow_ink_rank(held) > flow_ink_rank(ink) then
        return grid
    end
    return flow_put(grid, x, y, ink, flip, full)
end

-- The joint a connector carves in its source's bottom border: `┬` for a line that
-- stays single, `╦` for a thick one. A cell an earlier edge already carved keeps
-- the family it holds, so a solid edge arriving later never downgrades a thick
-- joint.
local function flow_carve_put(grid, x, y, thick)
    local held = grid_at(grid, x, y, " ")
    if held == "╦" then
        return grid
    end
    if thick then
        return grid_put(grid, x, y, "╦")
    end
    return grid_put(grid, x, y, "┬")
end

-- A run of readable text, mirrored in place rather than reversed, so a box label
-- stays a label in a mirrored layout.
local function flow_text(grid, text, x, y, flip, full)
    local span = core.cell_length(text)
    local start = x
    if flip then
        start = full - x - span
    end
    local out = grid
    for index = 0, span - 1 do
        local cell = core.cell_slice(text, index + 1, index + 1)
        out = grid_put(out, start + index, y, cell)
    end
    return out
end

return {
    grid_new = grid_new,
    grid_put = grid_put,
    grid_copy = grid_copy,
    grid_at = grid_at,
    flow_arms_new = flow_arms_new,
    flow_arms_set = flow_arms_set,
    flow_styled = flow_styled,
    flow_end_glyph = flow_end_glyph,
    flow_end_tail = flow_end_tail,
    flow_vflip = flow_vflip,
    flow_put = flow_put,
    flow_run_put = flow_run_put,
    flow_carve_put = flow_carve_put,
    flow_text = flow_text,
    FLOW_BODY_MIN = FLOW_BODY_MIN,
    FLOW_GUTTER = FLOW_GUTTER,
    FLOW_BAR_SPAN = FLOW_BAR_SPAN,
}

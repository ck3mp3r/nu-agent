-- Shared row helpers: labels, gutters and the horizontal rail run.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")

-- ─── rows, left to right ────────────────────────────────────────────────────

-- The row a gutter label takes: the row above the row its arrowhead lands in, the
-- nearest free row above or below that when another label or a head row holds it,
-- and the first row past the picture when the boxes have none left.
local function label_row(prefer, filled, tall, past)
    if not core.holds(filled, prefer) then
        return prefer
    end
    local row = prefer - 1
    while row >= 0 do
        if not core.holds(filled, row) then
            return row
        end
        row = row - 1
    end
    row = prefer + 1
    while row < tall do
        if not core.holds(filled, row) then
            return row
        end
        row = row + 1
    end
    return past
end

-- One gutter's label rows, in edge order: `rows` answers -1 for an edge that
-- carries no label. Every crossing edge lands a head on its target's row, so all
-- of those rows are held before the first label is placed. A gutter whose labels
-- outnumber the rows the boxes leave free answers rows past `floor`, and `grow`
-- is how many the card has to grow to hold them.
local function gutter_label_rows(edges, layer, mid_of, index, tall, floor)
    local count = #edges
    local filled, wants = {}, {}
    for at = 0, count - 1 do
        local edge = edges[at + 1]
        if layer[edge.from] == index and layer[edge.to] == index + 1 then
            local stop = mid_of[edge.to]
            filled[#filled + 1] = stop
            if edge.label ~= "" then
                wants[#wants + 1] = { at = at, prefer = stop - 1 }
            end
        end
    end
    local rows = {}
    for at = 0, count - 1 do
        rows[at + 1] = -1
    end
    local past = floor
    for _, want in ipairs(wants) do
        local row = label_row(want.prefer, filled, tall, past)
        filled[#filled + 1] = row
        rows[want.at + 1] = row
        if row >= past then
            past = row + 1
        end
    end
    return { rows = rows, grow = past - floor }
end

-- A rail's dash run from `from` up to `to` on `row`: every cell joins the
-- reservation and draws the arms both rails there hold, so a run crossing an
-- earlier rail's vertical reads as one junction.
local function rail_run_lr(grid, owned, from, to, row, flip, full, dashed, thick)
    local out = grid
    local cells = owned
    for at = from, to - 1 do
        cells = draw_box.rail_own(cells, at, row, true, true, false, false, dashed, thick)
        out = draw_mod.flow_put(out, at, row, draw_box.rail_glyph(cells, at, row), flip, full)
    end
    return { grid = out, owned = cells }
end

return {
    gutter_label_rows = gutter_label_rows,
    rail_run_lr = rail_run_lr,
}

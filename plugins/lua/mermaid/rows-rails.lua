-- Top-to-bottom rails: label holds, chain drops and the container box.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")

-- ─── rows, top to bottom ────────────────────────────────────────────────────

-- Whether the `span` cells from `at` on `row` meet a cell a label holds.
local function rail_label_holds(labels, at, row, span)
    for _, cell in ipairs(labels) do
        if cell.row == row and cell.at < at + span and at < cell.to then
            return true
        end
    end
    return false
end

-- Whether a cell a label holds stands in the column `at` between the rows `from`
-- and `to`, both ends included: the cells a descent would cut through.
local function rail_label_crosses(labels, at, from, to)
    for _, cell in ipairs(labels) do
        if cell.row >= from and cell.row <= to and cell.at <= at and at < cell.to then
            return true
        end
    end
    return false
end

-- A rail's dash run from `from` up to `to` on `row`: every cell joins the
-- reservation and draws the arms both rails there hold. A cell a label holds is
-- left alone: a run stops at the text instead of cutting the character that
-- stands in it.
local function rail_run_tb(grid, owned, labels, from, to, row, dashed, thick)
    local out = grid
    local cells = owned
    for at = from, to - 1 do
        if not rail_label_holds(labels, at, row, 1) then
            cells = draw_box.rail_own(cells, at, row, true, true, false, false, dashed, thick)
            out = draw_mod.grid_put(out, at, row, draw_box.rail_glyph(cells, at, row))
        end
    end
    return { grid = out, owned = cells }
end

-- A run of `count` cells holding `ch`.
local function flow_repeat(ch, count)
    local size = math.max(count, 0)
    local out = {}
    for index = 1, size do
        out[index] = ch
    end
    return table.concat(out)
end

-- The column a state card's connector leaves its box at. The chain convention
-- drops the vertical from the box's own center; a column that falls past the
-- target's top wall comes back onto the wall, so the head always stands over the
-- wall it points at.
local function flow_chain_drop(source, left, span)
    return math.min(math.max(left, source), left + span - 1)
end

-- Whether a connector's descent finds every cell of its column blank: the rows a
-- band leaves between a box and the elbow carry that band's note rows.
local function flow_drop_clear(grid, x, from, to)
    for row = from, to - 1 do
        if draw_mod.grid_at(grid, x, row, " ") ~= " " then
            return false
        end
    end
    return true
end

-- The column a connector descends in: the chain drop while the cells under it
-- are blank, and otherwise the cell nearest it along the target's top wall that
-- is.
local function flow_drop_pick(grid, drop, left, span, from, to)
    if flow_drop_clear(grid, drop, from, to) then
        return drop
    end
    local best = drop
    local kept = -1
    for at = left, left + span - 1 do
        if flow_drop_clear(grid, at, from, to) then
            local gap = math.max(at - drop, drop - at)
            if kept < 0 or gap < kept then
                best = at
                kept = gap
            end
        end
    end
    return best
end

-- One container's box: a titled top wall, the card its members drew between the
-- walls with a cell of padding, and a bottom wall.
local function flow_container_box(grid, left, top, span, title, card, full)
    local inner = span - 4
    local used = core.cell_length(title) + 5
    local top_row = "┌─ " .. title .. " " .. flow_repeat("─", span - used) .. "┐"
    local out = draw_mod.flow_text(grid, top_row, left, top, false, full)
    local row = top + 1
    for _, line in ipairs(card) do
        local room = inner - core.cell_length(line)
        out = draw_mod.flow_text(
            out,
            "│ " .. line .. flow_repeat(" ", room) .. " │",
            left,
            row,
            false,
            full
        )
        row = row + 1
    end
    local bottom = "└" .. flow_repeat("─", span - 2) .. "┘"
    return draw_mod.flow_text(out, bottom, left, top + #card + 1, false, full)
end

return {
    rail_label_holds = rail_label_holds,
    rail_label_crosses = rail_label_crosses,
    rail_run_tb = rail_run_tb,
    flow_chain_drop = flow_chain_drop,
    flow_drop_pick = flow_drop_pick,
    flow_container_box = flow_container_box,
}

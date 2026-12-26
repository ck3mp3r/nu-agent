-- Frame geometry: the frame edges, depths, text rows and wall runs of a
-- sequence card.

local core = require("core")
local draw_mod = require("draw")
local lanes_mod = require("sequence.lanes")

-- The cells a frame claims: the outer borders of the lanes its members use. A
-- frame with no member spans every lane, so its wall still draws around the
-- card.
local function seq_frame_edges(lanes, lane_of, labels, centers, padding)
    local used = {}
    if #lanes == 0 then
        used = { 0, #labels - 1 }
    else
        for _, id in ipairs(lanes) do
            used[#used + 1] = lane_of[id] or 0
        end
    end
    local lo = used[1]
    local hi = used[1]
    for _, one in ipairs(used) do
        lo = math.min(lo, one)
        hi = math.max(hi, one)
    end
    return {
        left = centers[lo + 1] - lanes_mod.seq_reach(labels[lo + 1], padding).left,
        right = centers[hi + 1] + lanes_mod.seq_reach(labels[hi + 1], padding).right,
    }
end

-- The deepest frame a body opens: the columns a card reserves past its lanes.
local function seq_frame_depth(body)
    local open = 0
    local deepest = 0
    for _, item in ipairs(body) do
        if item.kind == "frame_top" then
            open = open + 1
            deepest = math.max(deepest, open)
        elseif item.kind == "frame_bottom" then
            open = open - 1
        end
    end
    return deepest
end

-- A frame label cut to the cells its wall row has between the corner cells,
-- keeping one blank cell either side of the text.
local function seq_frame_text(label, left, right, width)
    local budget = math.min(right - left - 4, width - left - 4)
    if label == "" or budget < 2 then
        return ""
    end
    return core.label_cut(label, budget)
end

-- The cells a plan paints past the lanes it stands among: the note box, or the
-- loop a message into its own lane hooks beside that lane.
local function seq_plan_extent(plan)
    if plan.kind == "loop" then
        local hook = plan.hook
        local finish = plan.start + core.cell_length(plan.text)
        return { left = hook, right = math.max(hook + 2, finish - 1) }
    end
    if plan.kind ~= "note" then
        return nil
    end
    return { left = plan.left, right = plan.right }
end

-- The columns a frame must clear: every cell its members paint past the lane
-- boxes widens the wall of each frame they stand inside.
local function seq_frame_extents(plans)
    local need = {}
    for index = #plans, 1, -1 do
        local plan = plans[index]
        local extent = seq_plan_extent(plan)
        if extent ~= nil then
            for _, wall in ipairs(plan.walls or {}) do
                local held = need[wall.frame]
                if held == nil then
                    need[wall.frame] = { left = extent.left, right = extent.right }
                else
                    held.left = math.min(held.left, extent.left)
                    held.right = math.max(held.right, extent.right)
                end
            end
        end
    end
    return need
end

-- The cells a plan's row needs drawn.
local function seq_plan_reach(plan)
    local need = 0
    for _, wall in ipairs(plan.walls or {}) do
        need = math.max(need, wall.right + 1)
    end
    local kind = plan.kind
    if kind == "frame_top" or kind == "frame_div" or kind == "frame_bottom" or kind == "note" then
        need = math.max(need, plan.right + 1)
    end
    if kind == "loop" then
        need = math.max(need, plan.start - 1)
    end
    local text = plan.text or ""
    if text ~= "" then
        need = math.max(need, plan.start + core.cell_length(text) + 1)
    end
    return need
end

-- One cell, written only when the card has that column.
local function seq_put(grid, at, row, ch, full)
    if at >= full then
        return grid
    end
    return draw_mod.grid_put(grid, at, row, ch)
end

-- The side wall of every frame open at a plan's row, one `│` per frame either
-- side.
local function seq_walls_put(grid, plan, row, full)
    local out = grid
    for _, wall in ipairs(plan.walls or {}) do
        out = seq_put(out, wall.left, row, "│", full)
        out = seq_put(out, wall.right, row, "│", full)
    end
    return out
end

-- One frame wall row: the enclosing frames' side walls, this frame's corner
-- cells, the run between them, and its label when it has one.
local function seq_frame_row(grid, plan, row, open, close, full)
    local left = plan.left
    local right = plan.right
    local out = seq_walls_put(grid, plan, row, full)
    out = seq_put(out, left, row, open, full)
    out = seq_put(out, right, row, close, full)
    for _, at in ipairs(core.nu_range(left + 1, right)) do
        out = seq_put(out, at, row, "─", full)
    end
    local text = plan.text or ""
    if text ~= "" then
        local start = plan.start
        out = seq_put(out, start - 1, row, " ", full)
        out = draw_mod.flow_text(out, text, start, row, false, full)
        out = seq_put(out, start + core.cell_length(text), row, " ", full)
    end
    return out
end

return {
    seq_frame_edges = seq_frame_edges,
    seq_frame_depth = seq_frame_depth,
    seq_frame_text = seq_frame_text,
    seq_frame_extents = seq_frame_extents,
    seq_plan_reach = seq_plan_reach,
    seq_put = seq_put,
    seq_walls_put = seq_walls_put,
    seq_frame_row = seq_frame_row,
}

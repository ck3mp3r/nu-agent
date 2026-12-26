-- Lifeline geometry: the row heights, activation bars and box extents of a
-- sequence card.

local lanes_mod = require("sequence.lanes")

-- The rows an entry takes: a message between two lanes draws its text row and
-- the shaft row below it, a message into its own lane draws its loop on one row,
-- and every other entry draws one row.
local function seq_entry_height(item)
    local kind = item.kind
    if kind == "create" then
        if item.anchored then
            return 0
        end
        return 2
    end
    if kind ~= "message" then
        return 1
    end
    if item.message.from == item.message.to then
        return 1
    end
    return 2
end

-- The row each body entry starts on, counted from the first row under the boxes.
local function seq_body_rows(body)
    local row = 1
    local rows = {}
    for index, item in ipairs(body) do
        rows[index] = row
        row = row + seq_entry_height(item)
    end
    return rows
end

-- The activation bars a body opens: one span per activation that a later
-- deactivation closes.
local function seq_activation_spans(body, lane_of)
    local rows = seq_body_rows(body)
    local live = {}
    local spans = {}
    for index, item in ipairs(body) do
        local kind = item.kind
        local row = rows[index]
        if kind == "activate" then
            live[item.id] = { lane = lane_of[item.id], top = row }
        elseif kind == "deactivate" then
            local opened = live[item.id]
            if opened ~= nil then
                spans[#spans + 1] = { lane = opened.lane, top = opened.top, bottom = row }
                live[item.id] = nil
            end
        elseif kind == "message" then
            local message = item.message
            if message.to_active then
                live[message.to] = { lane = lane_of[message.to], top = row + 1 }
            end
            if message.from_deactivate then
                local opened = live[message.from]
                if opened ~= nil then
                    spans[#spans + 1] = { lane = opened.lane, top = opened.top, bottom = row }
                    live[message.from] = nil
                end
            end
        end
    end
    return spans
end

-- Whether a lane draws a bar on this row.
local function seq_lane_barred(spans, lane, row)
    for _, span in ipairs(spans) do
        if span.lane == lane and row >= span.top and row <= span.bottom then
            return true
        end
    end
    return false
end

-- The cells a lane's box claims: its label's padding either side of the lane
-- centre.
local function seq_box_extent(labels, centers, padding, lane)
    local reach = lanes_mod.seq_reach(labels[lane + 1], padding)
    local center = centers[lane + 1]
    return { left = center - reach.left, right = center + reach.right }
end

-- Where each lane's lifeline runs: a created lane starts under the box that
-- carries it, and a destroyed lane stops at the row that draws its `✕`.
local function seq_lane_bounds(plans)
    local starts, stops = {}, {}
    for _, plan in ipairs(plans) do
        if plan.kind == "destroy" then
            stops[plan.lane] = plan.row
        else
            for _, box in ipairs(plan.boxes or {}) do
                starts[box.lane] = plan.row + 1
            end
        end
    end
    return { starts = starts, stops = stops }
end

return {
    seq_entry_height = seq_entry_height,
    seq_body_rows = seq_body_rows,
    seq_activation_spans = seq_activation_spans,
    seq_lane_barred = seq_lane_barred,
    seq_box_extent = seq_box_extent,
    seq_lane_bounds = seq_lane_bounds,
}

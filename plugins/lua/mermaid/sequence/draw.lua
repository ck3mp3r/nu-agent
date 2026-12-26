-- The sequence card: the plans, rows and paint walk that draw a sequence block.

local core = require("core")
local draw_mod = require("draw")
local seq_parse = require("sequence.parse")
local lanes_mod = require("sequence.lanes")
local life_mod = require("sequence.life")
local frames_mod = require("sequence.frames")

-- One note prepared for drawing: the cells its box claims and the text it
-- centres between its walls.
local function seq_note_plan(note, lane_of, labels, centers, padding, width, reserve)
    local lanes = {}
    for index, id in ipairs(note.lanes) do
        lanes[index] = lane_of[id]
    end
    local kind = note.kind
    local extent
    if kind == "over" then
        local lo, hi = lanes[1], lanes[1]
        for _, one in ipairs(lanes) do
            lo = math.min(lo, one)
            hi = math.max(hi, one)
        end
        extent = {
            left = centers[lo + 1] - lanes_mod.seq_reach(labels[lo + 1], padding).left,
            right = centers[hi + 1] + lanes_mod.seq_reach(labels[hi + 1], padding).right,
        }
    else
        local lane = lanes[1]
        local center = centers[lane + 1]
        local reach = lanes_mod.seq_reach(labels[lane + 1], padding)
        local box = math.min(
            core.cell_length(note.text) + 4,
            math.max(width - 2 * reserve, 1)
        )
        local left
        if kind == "left" then
            left = math.max(center - reach.left - box, reserve)
        else
            left = math.min(center + reach.right + 1, width - reserve - box)
        end
        extent = { left = left, right = left + box - 1 }
    end
    local left = math.max(extent.left, 0)
    local right = math.min(extent.right, width - 1)
    local interior = right - left - 1
    local written = note.text
    local room = interior - 2
    local text
    if written == "" or interior < 2 then
        text = ""
    elseif core.cell_length(written) + 2 <= interior then
        text = " " .. written .. " "
    elseif room >= 2 then
        text = " " .. core.label_cut(written, room) .. " "
    else
        text = core.label_cut(written, interior)
    end
    return {
        kind = "note",
        left = left,
        right = right,
        start = left + 1 + math.floor((interior - core.cell_length(text)) / 2),
        text = text,
    }
end

-- One message prepared for drawing: the arrow between two lanes with its text
-- cut to the cells between them, or the loop a message into its own lane draws.
local function seq_message_plan(message, lane_of, centers, width, edge, avoid)
    local from = lane_of[message.from]
    local to = lane_of[message.to]
    if from == to then
        local center = centers[from + 1]
        local hook = center + 1
        if avoid ~= nil then
            hook = avoid.right + 2
        end
        local start = hook + 4
        return {
            dashed = message.dashed,
            filled = message.filled,
            kind = "loop",
            lane = from,
            hook = hook,
            start = start,
            text = lanes_mod.seq_text_cut(message.text, width - start),
        }
    end
    local lo = math.min(centers[from + 1], centers[to + 1])
    local hi = math.max(centers[from + 1], centers[to + 1])
    local left = lo + 1 + edge
    local right = hi - 1
    if avoid ~= nil then
        if avoid.left > lo then
            right = math.min(right, avoid.left - 2)
        end
        if avoid.right < hi then
            left = math.max(left, avoid.right + 2)
        end
    end
    local budget = math.max(right - left + 1, 0)
    local text = lanes_mod.seq_text_cut(message.text, budget)
    return {
        dashed = message.dashed,
        filled = message.filled,
        kind = "arrow",
        from = from,
        to = to,
        edge = edge,
        start = left + math.floor((budget - core.cell_length(text)) / 2),
        text = text,
    }
end

-- The plans the card draws, in source order: one per message, one per note, one
-- per `create` row, one per `destroy` row, and one per frame wall row.
local function seq_plans(body, created, lane_of, lanes, centers, width, extents)
    local labels = lanes.labels
    local padding = lanes.padding
    local depth = frames_mod.seq_frame_depth(body)
    local rows = life_mod.seq_body_rows(body)
    local spans = life_mod.seq_activation_spans(body, lane_of)
    local plans, walls, boxed = {}, {}, {}
    for index, item in ipairs(body) do
        local at = index - 1
        local kind = item.kind
        local row = rows[index]
        if kind == "frame_top" then
            local edges = frames_mod.seq_frame_edges(item.lanes, lane_of, labels, centers, padding)
            local offset = depth - 1 - #walls
            local base_left = math.max(edges.left - 1 - offset, 0)
            local base_right = edges.right + 1 + offset
            local held = extents[at]
            local cleared_left = base_left
            local cleared_right = base_right
            if held ~= nil then
                cleared_left = held.left - 1 - offset
                cleared_right = held.right + 1 + offset
            end
            local left = math.max(math.min(base_left, cleared_left), 0)
            local right = math.max(base_right, cleared_right)
            plans[#plans + 1] = {
                kind = "frame_top",
                frame = at,
                row = row,
                boxes = {},
                walls = lanes_mod.seq_list_of(walls),
                left = left,
                right = right,
                start = left + 3,
                text = frames_mod.seq_frame_text(item.label, left, right, width),
            }
            walls[#walls + 1] = { frame = at, left = left, right = right }
        elseif kind == "frame_div" or kind == "frame_bottom" then
            local own = walls[#walls]
            local left = own.left
            local right = own.right
            local label = ""
            if kind == "frame_div" then
                label = item.label
            end
            local open_walls = lanes_mod.seq_list_of(walls)
            open_walls[#open_walls] = nil
            plans[#plans + 1] = {
                kind = kind,
                row = row,
                boxes = {},
                walls = open_walls,
                left = left,
                right = right,
                start = left + 3,
                text = frames_mod.seq_frame_text(label, left, right, width),
            }
            if kind == "frame_bottom" then
                walls = open_walls
            end
        elseif kind == "destroy" then
            plans[#plans + 1] = {
                kind = "destroy",
                row = row,
                boxes = {},
                lane = lane_of[item.id],
                walls = lanes_mod.seq_list_of(walls),
            }
        elseif kind == "note" then
            local plan = seq_note_plan(item.note, lane_of, labels, centers, padding, width, depth)
            plan.row = row
            plan.boxes = {}
            plan.walls = lanes_mod.seq_list_of(walls)
            plans[#plans + 1] = plan
        elseif kind == "activate" or kind == "deactivate" then
            plans[#plans + 1] = {
                kind = kind,
                row = row,
                boxes = {},
                walls = lanes_mod.seq_list_of(walls),
            }
        elseif kind == "create" then
            local boxes = {}
            if not item.anchored then
                local lane = lane_of[item.id]
                local extent = life_mod.seq_box_extent(labels, centers, padding, lane)
                boxes[1] = { left = extent.left, right = extent.right, lane = lane }
            end
            plans[#plans + 1] = {
                kind = "create",
                row = row,
                boxes = boxes,
                walls = lanes_mod.seq_list_of(walls),
            }
        else
            local message = item.message
            local from_lane = lane_of[message.from]
            local to_lane = lane_of[message.to]
            local low = math.min(from_lane, to_lane)
            local edge = 0
            if life_mod.seq_lane_barred(spans, low, row) then
                edge = 1
            end
            local boxes = {}
            for _, lane in ipairs(lanes_mod.seq_uniq({ from_lane, to_lane })) do
                if core.holds(created, lane) and not core.holds(boxed, lane) then
                    local extent = life_mod.seq_box_extent(labels, centers, padding, lane)
                    boxes[#boxes + 1] = { left = extent.left, right = extent.right, lane = lane }
                end
            end
            for _, box in ipairs(boxes) do
                boxed[#boxed + 1] = box.lane
            end
            local avoid = nil
            if #boxes > 0 then
                local left, right = boxes[1].left, boxes[1].right
                for _, box in ipairs(boxes) do
                    left = math.min(left, box.left)
                    right = math.max(right, box.right)
                end
                avoid = { left = left, right = right }
            end
            local plan = seq_message_plan(message, lane_of, centers, width, edge, avoid)
            plan.row = row
            plan.boxes = boxes
            plan.walls = lanes_mod.seq_list_of(walls)
            plans[#plans + 1] = plan
        end
    end
    return plans
end

-- One arrow between two lanes: a shaft of `─`, spaced when the block wrote the
-- dashed form so the last cell before the head is always a dash, ending in the
-- arrowhead beside the target's lifeline.
local function seq_shaft(grid, plan, row, centers)
    local from = centers[plan.from + 1]
    local to = centers[plan.to + 1]
    local dashed = plan.dashed
    local filled = plan.filled
    local edge = plan.edge or 0
    local out = grid
    if to > from then
        local head = to - 1
        for _, at in ipairs(core.nu_range(from + 1 + edge, head)) do
            local ch = "─"
            if dashed and (head - 1 - at) % 2 == 1 then
                ch = " "
            end
            out = draw_mod.grid_put(out, at, row, ch)
        end
        out = draw_mod.grid_put(out, head, row, filled and "▶" or ">")
    else
        local head = to + 1
        for _, at in ipairs(core.nu_range(head + 1, from)) do
            local ch = "─"
            if dashed and (at - head - 1) % 2 == 1 then
                ch = " "
            end
            out = draw_mod.grid_put(out, at, row, ch)
        end
        out = draw_mod.grid_put(out, head, row, filled and "◀" or "<")
    end
    return out
end

-- One note row: the box's corners on the cells its plan claims, `─` between
-- them, and the text centred over the dashes.
local function seq_note_row(grid, plan, row, full)
    local left = plan.left
    local right = plan.right
    local out = frames_mod.seq_put(grid, left, row, "┌", full)
    out = frames_mod.seq_put(out, right, row, "┐", full)
    for _, at in ipairs(core.nu_range(left + 1, right)) do
        out = frames_mod.seq_put(out, at, row, "─", full)
    end
    if plan.text ~= "" then
        out = draw_mod.flow_text(out, plan.text, plan.start, row, false, full)
    end
    return out
end

-- One card line as it prints: the blanks after the last drawn cell dropped, and
-- the line cut to the card's width when even the tight rung's lane set stands
-- wider than the card.
local function seq_line_fit(line, width)
    if width < 1 then
        return ""
    end
    local drawn = core.trim_right(line)
    if core.cell_length(drawn) <= width then
        return drawn
    end
    return core.trim_right(core.cell_slice(drawn, 1, width))
end

-- One participant box on one row: its corners, the dashes either side of the
-- label, and the label itself.
local function seq_box_row(grid, label, center, padding, row, full)
    local span = core.cell_length(label)
    local reach = lanes_mod.seq_reach(label, padding)
    local left = center - reach.left
    local right = center + reach.right
    local label_at = left + padding
    local out = frames_mod.seq_put(grid, left, row, "┌", full)
    for _, at in ipairs(core.nu_range(left + 1, label_at)) do
        out = frames_mod.seq_put(out, at, row, "─", full)
    end
    for _, at in ipairs(core.nu_range(label_at + span, right)) do
        out = frames_mod.seq_put(out, at, row, "─", full)
    end
    out = frames_mod.seq_put(out, right, row, "┐", full)
    return draw_mod.flow_text(out, label, label_at, row, false, full)
end

-- The activation bars: `┐` where a span opens, `│` across it, `┘` where it
-- closes, in the column one cell right of the lane's lifeline.
local function seq_bars(grid, spans, centers, full)
    local out = grid
    for _, span in ipairs(spans) do
        local at = centers[span.lane + 1] + 1
        local top = span.top
        local bottom = span.bottom
        out = frames_mod.seq_put(out, at, top, "┐", full)
        if bottom > top + 1 then
            for _, row in ipairs(core.nu_range(top + 1, bottom)) do
                out = frames_mod.seq_put(out, at, row, "│", full)
            end
        end
        out = frames_mod.seq_put(out, at, bottom, "┘", full)
    end
    return out
end

-- The card for a sequence block: the participant boxes over their lifelines,
-- one row per message in source order, each note on its own row above the
-- message it precedes, the walls of every frame around the rows its members
-- claim, and the bar an activation opens beside a lifeline until the message
-- that closes it.
local function render_sequence(content, width)
    local ok, parsed = pcall(seq_parse.parse_sequence, content)
    if not ok then
        return core.fallback_card(content, width)
    end
    local participants = lanes_mod.seq_ordered(parsed.participants, parsed.messages)
    local lane_of = lanes_mod.seq_lane_of(participants)
    local body = parsed.body
    -- A frame's walls are their own cells, so the lane ladder pays for one
    -- column either side per level of nesting before it sizes the boxes.
    local depth = frames_mod.seq_frame_depth(body)
    local lanes = lanes_mod.seq_lanes(lanes_mod.seq_labels(participants), math.max(width - 2 * depth, 1))
    local padding = lanes.padding
    local centers = {}
    for index, center in ipairs(lanes.centers) do
        centers[index] = center + depth
    end
    local created = {}
    for index, one in ipairs(participants) do
        if one.created then
            created[#created + 1] = index - 1
        end
    end
    local spans = life_mod.seq_activation_spans(body, lane_of)
    local rough = seq_plans(body, created, lane_of, lanes, centers, width, {})
    local plans = seq_plans(
        body, created, lane_of, lanes, centers, width, frames_mod.seq_frame_extents(rough)
    )
    local drawn = 1
    for _, item in ipairs(body) do
        drawn = drawn + life_mod.seq_entry_height(item)
    end
    local height = math.max(drawn, 2)
    local natural = lanes.span + 2 * depth
    for _, plan in ipairs(plans) do
        local reach = math.min(frames_mod.seq_plan_reach(plan), width)
        if reach > natural then
            natural = reach
        end
    end
    local bounds = life_mod.seq_lane_bounds(plans)
    local grid = draw_mod.grid_new(height, natural)
    for index = 0, #centers - 1 do
        if not core.holds(created, index) then
            grid = seq_box_row(grid, lanes.labels[index + 1], centers[index + 1], padding, 0, natural)
        end
    end
    for index = 0, #centers - 1 do
        local start = bounds.starts[index] or 1
        local stop = bounds.stops[index] or (height - 1)
        if start <= stop then
            for row = start, stop do
                grid = draw_mod.grid_put(grid, centers[index + 1], row, "│")
            end
        end
    end
    grid = seq_bars(grid, spans, centers, natural)
    for _, plan in ipairs(plans) do
        local row = plan.row
        local text = plan.text or ""
        local kind = plan.kind
        for _, box in ipairs(plan.boxes or {}) do
            local lane = box.lane
            grid = seq_box_row(
                grid, lanes.labels[lane + 1], centers[lane + 1], padding, row, natural
            )
        end
        if kind == "frame_top" then
            grid = frames_mod.seq_frame_row(grid, plan, row, "┌", "┐", natural)
        elseif kind == "frame_div" then
            grid = frames_mod.seq_frame_row(grid, plan, row, "├", "┤", natural)
        elseif kind == "frame_bottom" then
            grid = frames_mod.seq_frame_row(grid, plan, row, "└", "┘", natural)
        elseif kind == "destroy" then
            grid = frames_mod.seq_walls_put(grid, plan, row, natural)
            grid = frames_mod.seq_put(grid, centers[plan.lane + 1], row, "✕", natural)
        elseif kind == "note" then
            grid = frames_mod.seq_walls_put(grid, plan, row, natural)
            grid = seq_note_row(grid, plan, row, natural)
        elseif kind == "activate" or kind == "deactivate" then
            grid = frames_mod.seq_walls_put(grid, plan, row, natural)
        elseif kind == "create" then
            grid = frames_mod.seq_walls_put(grid, plan, row, natural)
        elseif kind == "loop" then
            grid = frames_mod.seq_walls_put(grid, plan, row, natural)
            local hook = plan.hook
            grid = frames_mod.seq_put(grid, hook, row, "└", natural)
            grid = frames_mod.seq_put(grid, hook + 1, row, "─", natural)
            grid = frames_mod.seq_put(grid, hook + 2, row, plan.filled and "▶" or ">", natural)
            if text ~= "" then
                grid = draw_mod.flow_text(grid, text, plan.start, row, false, natural)
            end
        else
            grid = frames_mod.seq_walls_put(grid, plan, row, natural)
            if text ~= "" then
                grid = draw_mod.flow_text(grid, text, plan.start, row, false, natural)
            end
            grid = frames_mod.seq_walls_put(grid, plan, row + 1, natural)
            grid = seq_shaft(grid, plan, row + 1, centers)
        end
    end
    local out = {}
    for index, row in ipairs(grid) do
        out[index] = seq_line_fit(table.concat(row), width)
    end
    return table.concat(out, "\n")
end

return {
    render_sequence = render_sequence,
}

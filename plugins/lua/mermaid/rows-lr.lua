-- Rows, left to right: the container slot, wall edge and `flow_rows_lr`.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local layout = require("layout")
local rows_mod = require("rows")

-- One container's slot in a horizontal layout: the titled top wall, the card its
-- members drew between the walls, and the bottom wall. The corners are placed
-- through the mirror, so a right-to-left card draws the slot the other way round,
-- and the card's own lines keep their reading order.
local function flow_container_slot(grid, left, top, span, title, card, flip, full)
    local last = left + span - 1
    local bottom = top + #card + 1
    local out = grid
    for at = 1, span - 2 do
        out = draw_mod.flow_put(out, left + at, top, "─", flip, full)
        out = draw_mod.flow_put(out, left + at, bottom, "─", flip, full)
    end
    out = draw_mod.flow_put(out, left, top, "┌", flip, full)
    out = draw_mod.flow_put(out, last, top, "┐", flip, full)
    out = draw_mod.flow_put(out, left, bottom, "└", flip, full)
    out = draw_mod.flow_put(out, last, bottom, "┘", flip, full)
    out = draw_mod.flow_text(out, "─ " .. title .. " ", left + 1, top, flip, full)
    for _, row in ipairs(core.nu_range(top + 1, bottom)) do
        out = draw_mod.flow_put(out, left, row, "│", flip, full)
        out = draw_mod.flow_put(out, last, row, "│", flip, full)
    end
    local row = top + 1
    for _, line in ipairs(card) do
        out = draw_mod.flow_text(out, line, left + 2, row, flip, full)
        row = row + 1
    end
    return out
end

-- Whether an edge names a container. A container is a wall box to the rails: a
-- rank-skip edge that touches one is a wall connection, never a run.
local function wall_edge(cluster_of, edge)
    return cluster_of[edge.from] ~= nil or cluster_of[edge.to] ~= nil
end

-- The card's lines for a horizontal flow. Layers become columns; the gutter
-- between two columns holds the arrows that cross it, and an edge that skips a
-- column is carried below the boxes on a rail of its own. A container rides its
-- column as one slot of its own.
local function flow_rows_lr(graph, flip, gutter)
    local nodes = graph.nodes
    local edges = graph.edges
    local names = {}
    for _, node in ipairs(nodes) do
        names[#names + 1] = node.name
    end
    local layer = layout.flow_layers(names, edges)
    local bands = layout.flow_columns(names, layer)
    local many = #bands
    local label_of, shape_of = {}, {}
    for _, node in ipairs(nodes) do
        label_of[node.name] = node.label
        shape_of[node.name] = node.shape or ""
    end
    local clusters = graph.clusters or {}
    local cluster_of = {}
    for _, cluster in ipairs(clusters) do
        cluster_of[cluster.id] = cluster
    end

    -- A box is its label plus a cell of padding either side, and no narrower than
    -- the family's floor. A container is one slot of the column: the card its
    -- members drew between two walls, or the title wall alone when it holds none.
    local span_of, height_of = {}, {}
    for _, node in ipairs(nodes) do
        local name = node.name
        local cluster = cluster_of[name]
        if cluster ~= nil then
            local card = cluster.card or {}
            local inner = 0
            for _, line in ipairs(card) do
                local wide = core.cell_length(line)
                if wide > inner then
                    inner = wide
                end
            end
            local title = cluster.title or name
            span_of[name] = math.max(inner + 4, core.cell_length(title) + 6)
            height_of[name] = #card + 2
        else
            local extra = draw_box.flow_shape_extra(shape_of[name])
            local span = core.cell_length(label_of[name]) + 2 + extra
            local body = span
            if span <= draw_mod.FLOW_BODY_MIN then
                body = draw_mod.FLOW_BODY_MIN
            end
            span_of[name] = body + 2
            height_of[name] = 3
        end
    end

    -- A column is as wide as its widest box and as tall as its stack of boxes, one
    -- blank row between two of them; the columns hang from the same top so the
    -- arrows between them stay level.
    local widths, heights, offset_of = {}, {}, {}
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local widest = 0
        local at = 0
        for slot = 1, #band do
            local name = band[slot]
            local span = span_of[name]
            if span > widest then
                widest = span
            end
            if slot > 1 then
                at = at + height_of[band[slot - 1]] + 1
            end
            offset_of[name] = at
        end
        widths[index + 1] = widest
        local last_height = 0
        if band[#band] ~= nil then
            last_height = height_of[band[#band]]
        end
        heights[index + 1] = at + last_height
    end
    local tall = core.largest(heights)
    local top_of, mid_of = {}, {}
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local hang = math.floor((tall - heights[index + 1]) / 2)
        for _, name in ipairs(band) do
            local top = hang + offset_of[name]
            local center = math.floor(height_of[name] / 2)
            top_of[name] = top
            mid_of[name] = top + center
        end
    end

    -- An edge label sits above its arrow, so its gutter is as wide as the longest
    -- label crossing it plus a cell either side. One cell always stays between two
    -- boxes whose arrows turn, though: an elbow needs a column to stand in.
    local gutters = {}
    for index = 0, many - 2 do
        local widest = gutter
        for _, edge in ipairs(edges) do
            if layer[edge.from] == index and layer[edge.to] == index + 1 then
                if edge.label ~= "" then
                    local span = core.cell_length(edge.label) + 2
                    if span > widest then
                        widest = span
                    end
                end
                if mid_of[edge.from] ~= mid_of[edge.to] and widest < 1 then
                    widest = 1
                end
            end
        end
        gutters[index + 1] = widest
    end

    -- A rail whose source has another box under it in the same column cannot
    -- descend where it stands: a column of its own stands reserved beside every
    -- such source.
    local extra = {}
    for index = 0, many - 1 do
        extra[index + 1] = 0
    end
    for _, edge in ipairs(edges) do
        if not wall_edge(cluster_of, edge) then
            local start = layer[edge.from]
            local stop = layer[edge.to]
            if start ~= nil and stop ~= nil and stop ~= start + 1 then
                if bands[start + 1][#bands[start + 1]] ~= edge.from then
                    extra[start + 1] = extra[start + 1] + 1
                end
            end
        end
    end

    local lefts = {}
    local x = 0
    for index = 0, many - 2 do
        lefts[#lefts + 1] = x
        x = x + widths[index + 1] + extra[index + 1] + gutters[index + 1]
    end
    lefts[#lefts + 1] = x
    local full = x + widths[many] + extra[many]

    local rails = 0
    for _, edge in ipairs(edges) do
        if not wall_edge(cluster_of, edge) then
            local from = layer[edge.from]
            local to = layer[edge.to]
            if from ~= nil and to ~= nil and to ~= from + 1 then
                rails = rails + 1
            end
        end
    end
    local base = tall
    if rails > 0 then
        base = tall + rails + 1
    end

    -- Labels are placed before the card is cut: a gutter whose labelled edges
    -- outnumber the rows the boxes leave free takes rows of its own past the
    -- picture, and the card grows to hold them.
    local gutter_rows, grow = {}, 0
    for index = 0, many - 2 do
        local chosen = rows_mod.gutter_label_rows(edges, layer, mid_of, index, tall, base)
        gutter_rows[index + 1] = chosen
        if chosen.grow > grow then
            grow = chosen.grow
        end
    end
    local height = base + grow

    local grid = draw_mod.grid_new(height, full)
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local left = lefts[index + 1]
        local span = widths[index + 1]
        for _, name in ipairs(band) do
            local cluster = cluster_of[name]
            if cluster ~= nil then
                grid = flow_container_slot(
                    grid,
                    left,
                    top_of[name],
                    span,
                    cluster.title or name,
                    cluster.card or {},
                    flip,
                    full
                )
            else
                grid = draw_box.flow_box(
                    grid,
                    left,
                    top_of[name],
                    span,
                    label_of[name],
                    shape_of[name],
                    flip,
                    full
                )
            end
        end
    end

    -- The gutter between two columns: each edge crossing it arms a cell at its
    -- source row, a cell at its target row, and the cells between them. A label of
    -- the gutter takes the row picked for it above, which no head row and no other
    -- label holds.
    for index = 0, many - 2 do
        local first = lefts[index + 1] + widths[index + 1] + extra[index + 1]
        local last = first + gutters[index + 1] - 1
        local rows = gutter_rows[index + 1].rows
        local arms = draw_mod.flow_arms_new(tall)
        local labels, heads, origins = {}, {}, {}
        for at = 0, #edges - 1 do
            local edge = edges[at + 1]
            local name, to = edge.from, edge.to
            if layer[name] == index and layer[to] == index + 1 then
                local start = mid_of[name]
                local stop = mid_of[to]
                local dashed = edge.dashed or false
                local thick = edge.thick or false
                local from_end = edge.from_end or "none"
                local to_end = edge.to_end or "arrow"
                draw_mod.flow_arms_set(arms, start, "l", dashed, thick)
                draw_mod.flow_arms_set(arms, stop, "r", dashed, thick)
                if start ~= stop then
                    if start < stop then
                        draw_mod.flow_arms_set(arms, start, "d", dashed, thick)
                        draw_mod.flow_arms_set(arms, stop, "u", dashed, thick)
                    else
                        draw_mod.flow_arms_set(arms, start, "u", dashed, thick)
                        draw_mod.flow_arms_set(arms, stop, "d", dashed, thick)
                    end
                    local lo = math.min(start, stop)
                    local hi = math.max(start, stop)
                    for row = lo + 1, hi - 1 do
                        draw_mod.flow_arms_set(arms, row, "u", dashed, thick)
                        draw_mod.flow_arms_set(arms, row, "d", dashed, thick)
                    end
                end
                -- The dash run belongs to the row the head stands on: the line
                -- leaves the source, turns in the gutter, and runs beside its
                -- arrowhead.
                if last > first + 1 then
                    for cell = first + 1, last - 1 do
                        grid = draw_mod.flow_run_put(grid, cell, stop, "─", dashed, flip, full, thick)
                    end
                end
                heads[#heads + 1] = { row = stop, kind = to_end, dashed = dashed, thick = thick }
                -- The source end takes the first cell the edge holds past the
                -- source's border: the cell a straight crossing opens with.
                if from_end ~= "none" and start == stop then
                    origins[#origins + 1] = {
                        row = start,
                        kind = from_end,
                        dashed = dashed,
                        thick = thick,
                    }
                end
                local row = rows[at + 1]
                if row >= 0 then
                    labels[#labels + 1] = { row = row, label = edge.label }
                end
            end
        end
        -- A gutter of no cells has no column of its own to write: the arrowhead
        -- stands in the source box's border and the target box keeps its wall.
        if gutters[index + 1] > 0 then
            for row = 0, tall - 1 do
                local glyph = draw_mod.flow_styled(arms[row + 1])
                if glyph ~= "" then
                    grid = draw_mod.flow_put(grid, first, row, glyph, flip, full)
                end
            end
        end
        -- The source end goes down after the arms, so the head stands in the first
        -- cell of the crossing rather than under a junction it shares the cell
        -- with.
        if gutters[index + 1] > 0 and first < last then
            for _, origin in ipairs(origins) do
                grid = draw_box.flow_end_put(
                    grid, first, origin.row, origin.kind, "◀", 1, 0, flip, full,
                    origin.dashed, origin.thick
                )
            end
        end
        -- The arrowhead goes down last, so a one-cell gutter reads as the arrow it
        -- carries rather than as the junction it shares the cell with.
        for _, head in ipairs(heads) do
            grid = draw_box.flow_end_put(
                grid, last, head.row, head.kind, "▶", -1, 0, flip, full,
                head.dashed, head.thick
            )
        end
        for _, label in ipairs(labels) do
            grid = draw_mod.flow_text(grid, label.label, first + 1, label.row, flip, full)
        end
    end

    -- A rail carries an edge that does not reach the next column: down out of the
    -- source, across below the boxes, and up into the target. A source with another
    -- box under it has no room to descend where it stands: the rail turns out of
    -- the column on the free row below the box and descends in the cell reserved
    -- beside the band. Both walks read the picture the boxes and the arrows between
    -- them drew, so one rail never reroutes another.
    local drawn = draw_mod.grid_copy(grid)
    local rail = 0
    local taken = {}
    local owned = {}
    for index = 0, many - 1 do
        taken[index + 1] = 0
    end
    for _, edge in ipairs(edges) do
        local name, to = edge.from, edge.to
        local dashed = edge.dashed or false
        local thick = edge.thick or false
        local from_end = edge.from_end or "none"
        local to_end = edge.to_end or "arrow"
        if not wall_edge(cluster_of, edge) then
            local start = layer[name]
            local stop = layer[to]
            if start ~= nil and stop ~= nil and stop ~= start + 1 then
                local below = mid_of[name] + 1
                local above = mid_of[to] + 1
                local from = draw_box.flow_center(lefts[start + 1], widths[start + 1])
                local into = draw_box.flow_center(lefts[stop + 1], widths[stop + 1])
                local across = tall + 1 + rail
                local lo = math.min(from, into)
                local hi = math.max(from, into)
                rail = rail + 1
                owned = draw_box.rail_own(owned, from, below, true, true, false, true, dashed, thick)
                grid = draw_mod.flow_put(grid, from, below, draw_box.rail_glyph(owned, from, below), flip, full)
                if bands[start + 1][#bands[start + 1]] == name then
                    for row = below + 1, across - 1 do
                        owned = draw_box.rail_own(owned, from, row, false, false, true, true, dashed, thick)
                        grid = draw_mod.flow_put(grid, from, row, draw_box.rail_glyph(owned, from, row), flip, full)
                    end
                    -- The source end takes the first cell of that descent, under
                    -- the `┬` joint the source's own border carries.
                    if from_end ~= "none" then
                        grid = draw_box.flow_end_put(
                            grid, from, below + 1, from_end, "▲", 0, 1, flip, full, dashed, thick
                        )
                    end
                    local leftward = into < from
                    local run = rows_mod.rail_run_lr(grid, owned, lo + 1, hi, across, flip, full, dashed, thick)
                    grid = run.grid
                    owned = run.owned
                    owned = draw_box.rail_own(owned, from, across, leftward, not leftward, true, false, dashed, thick)
                    grid = draw_mod.flow_put(grid, from, across, draw_box.rail_glyph(owned, from, across), flip, full)
                    owned = draw_box.rail_own(owned, into, across, not leftward, leftward, true, false, dashed, thick)
                    grid = draw_mod.flow_put(grid, into, across, draw_box.rail_glyph(owned, into, across), flip, full)
                else
                    local side = lefts[start + 1] + widths[start + 1] + taken[start + 1]
                    taken[start + 1] = taken[start + 1] + 1
                    lo = math.min(into, side)
                    hi = math.max(into, side)
                    owned = draw_box.rail_own(owned, from, below + 1, false, true, true, false, dashed, thick)
                    grid = draw_mod.flow_put(grid, from, below + 1, draw_box.rail_glyph(owned, from, below + 1), flip, full)
                    local along = rows_mod.rail_run_lr(
                        grid, owned, from + 1, side, below + 1, flip, full, dashed, thick
                    )
                    grid = along.grid
                    owned = along.owned
                    owned = draw_box.rail_own(owned, side, below + 1, true, false, false, true, dashed, thick)
                    grid = draw_mod.flow_put(grid, side, below + 1, draw_box.rail_glyph(owned, side, below + 1), flip, full)
                    for row = below + 2, across - 1 do
                        owned = draw_box.rail_own(owned, side, row, false, false, true, true, dashed, thick)
                        grid = draw_mod.flow_put(grid, side, row, draw_box.rail_glyph(owned, side, row), flip, full)
                    end
                    owned = draw_box.rail_own(owned, side, across, true, false, true, false, dashed, thick)
                    grid = draw_mod.flow_put(grid, side, across, draw_box.rail_glyph(owned, side, across), flip, full)
                    local run = rows_mod.rail_run_lr(grid, owned, lo + 1, hi, across, flip, full, dashed, thick)
                    grid = run.grid
                    owned = run.owned
                    owned = draw_box.rail_own(owned, into, across, false, true, true, false, dashed, thick)
                    grid = draw_mod.flow_put(grid, into, across, draw_box.rail_glyph(owned, into, across), flip, full)
                end
                -- How far up the chain climbs: the cells the boxes leave clear
                -- between the rail's own row and the head, and nothing else. The
                -- grid holds the card mirrored when the flow reads right to left, so
                -- the walk reads the column the chain wrote in.
                local column = into
                if flip then
                    column = full - 1 - into
                end
                local meet = across
                local reach = across - 1
                while reach > above do
                    if draw_mod.grid_at(drawn, column, reach, " ") ~= " " then
                        break
                    end
                    meet = reach
                    reach = reach - 1
                end
                for row = meet, across - 1 do
                    owned = draw_box.rail_own(owned, into, row, false, false, true, true, dashed, thick)
                    grid = draw_mod.flow_put(grid, into, row, draw_box.rail_glyph(owned, into, row), flip, full)
                end
                grid = draw_box.flow_end_put(
                    grid, into, above + 1, to_end, "▲", 0, 1, flip, full, dashed, thick
                )
                local label = edge.label
                if label ~= "" and (hi - lo) > (core.cell_length(label) + 4) then
                    grid = draw_mod.flow_text(grid, label, lo + 2, across, flip, full)
                end
            end
        end
    end

    local out = {}
    for _, row in ipairs(grid) do
        out[#out + 1] = table.concat(row)
    end
    return out
end

return {
    flow_rows_lr = flow_rows_lr,
}

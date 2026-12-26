-- Rows, top to bottom: the layered layout `flow_rows_tb` draws a flowchart-family
-- graph into a card.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local layout = require("layout")
local rows_rails = require("rows-rails")
local note_rows = require("note-rows")
local rows_tb_channels = require("rows-tb-channels")

-- The card's lines for a vertical flow. Layers become rows; the gutter is the
-- channel's depth between the rows under a layer, and the room two boxes of a
-- layer keep.
local function flow_rows_tb(graph, flip, gutter)
    if gutter == nil then
        gutter = draw_mod.FLOW_GUTTER
    end
    local nodes = graph.nodes
    local edges = graph.edges
    local names = {}
    for _, node in ipairs(nodes) do
        names[#names + 1] = node.name
    end
    local layer = layout.flow_layers(names, edges)
    local bands = layout.flow_columns(names, layer)
    local many = #bands
    local label_of, shape_of, bar_of, rows_of = {}, {}, {}, {}
    for _, node in ipairs(nodes) do
        label_of[node.name] = node.label
        shape_of[node.name] = node.shape or ""
        bar_of[node.name] = node.bar or ""
        rows_of[node.name] = node.rows or {}
    end
    local cluster_list = graph.clusters or {}
    local cluster_of = {}
    for _, cluster in ipairs(cluster_list) do
        cluster_of[cluster.id] = cluster
    end
    -- The notes the block attaches to its states, and the ones that name no drawn id.
    local split = note_rows.flow_notes_split(graph.notes or {}, names)
    local notes_of, free = split.of, split.free
    local widths, heights = {}, {}
    for _, node in ipairs(nodes) do
        local name = node.name
        local cluster = cluster_of[name]
        local wide, tall
        if cluster ~= nil then
            local card = cluster.card or {}
            local inner = 0
            for _, line in ipairs(card) do
                local one = core.cell_length(line)
                if one > inner then
                    inner = one
                end
            end
            local title = cluster.title or name
            wide = math.max(inner + 4, core.cell_length(title) + 6)
            tall = #card + 2
        elseif bar_of[name] ~= "" then
            -- A bar is its own one-row run: no walls stand around it, and the label
            -- it was declared with is never drawn.
            wide = draw_mod.FLOW_BAR_SPAN
            tall = 1
        else
            -- A box's size is the longest of its title and member rows, plus the
            -- walls and the cells its shape spends; a rows box is taller.
            local size = draw_box.flow_node_size(label_of[name], shape_of[name], rows_of[name])
            wide = size.wide
            tall = size.tall
        end
        widths[name] = wide
        heights[name] = tall + #(notes_of[name] or {})
    end

    -- Boxes of one layer stand shoulder to shoulder, in the order the block named
    -- them. A state carrying notes reserves the width of the widest note row beside
    -- its box, so the annotation stands inside its own band.
    local left_of, band_width = {}, {}
    for _, band in ipairs(bands) do
        local at = 0
        for _, name in ipairs(band) do
            left_of[name] = at
            local cells = note_rows.flow_note_cells(widths[name], notes_of[name] or {})
            at = at + cells + gutter
        end
        band_width[#band_width + 1] = at - gutter
    end
    local across = core.largest(band_width)
    local channel = draw_box.flow_channel_depth(gutter)

    -- An edge that does not reach the next layer runs down a channel of its own
    -- beside the boxes, so no box ever has a line through it. An edge that names a
    -- container is a wall connection, never a rail, so it reserves no channel.
    local rails = 0
    for _, edge in ipairs(edges) do
        if cluster_of[edge.from] == nil and cluster_of[edge.to] == nil then
            local from = layer[edge.from]
            local to = layer[edge.to]
            if from ~= nil and to ~= nil and to ~= from + 1 then
                rails = rails + 1
            end
        end
    end
    -- The state family draws its connector by the chain convention: the box's
    -- bottom border stays whole, and the vertical drops from the box's own center
    -- with the head in the row under it.
    local chain = graph.state or false
    local out_of, into_of = {}, {}
    for _, edge in ipairs(edges) do
        local up = layer[edge.from]
        local down = layer[edge.to]
        if up ~= nil and down ~= nil and down == up + 1 then
            local name, ending = edge.from, edge.to
            out_of[name] = (out_of[name] or 0) + 1
            into_of[ending] = (into_of[ending] or 0) + 1
        end
    end

    -- A transition label stands beside its arrowhead, so the card is as wide as the
    -- widest label placed there needs.
    local labelled = 0
    for _, edge in ipairs(edges) do
        if edge.label ~= "" then
            local name, ending = edge.from, edge.to
            local up = layer[name]
            local down = layer[ending]
            if up ~= nil and down ~= nil and down == up + 1 then
                local source = draw_box.flow_center(left_of[name], widths[name])
                local target = draw_box.flow_center(left_of[ending], widths[ending])
                local alone = (out_of[name] or 0) == 1 and (into_of[ending] or 0) == 1
                local tip = target
                if chain and alone and bar_of[name] == "" then
                    tip = rows_rails.flow_chain_drop(source, left_of[ending], widths[ending])
                end
                local need = tip + 2 + core.cell_length(edge.label)
                if need > labelled then
                    labelled = need
                end
            end
        end
    end
    local edge_width = across
    if rails > 0 then
        edge_width = across + rails * 2
    end
    -- A free note stands below every band, so its row sets the card's width alone.
    local full = math.max(math.max(edge_width, labelled), note_rows.flow_note_need(free))

    -- Bands take the height of their tallest member: a container band holds the
    -- card its members drew, a plain box is three rows, and a bar one.
    local band_heights = {}
    for _, band in ipairs(bands) do
        local tallest = 1
        for _, name in ipairs(band) do
            local one = heights[name]
            if one > tallest then
                tallest = one
            end
        end
        band_heights[#band_heights + 1] = tallest
    end
    local starts = {}
    local at = 0
    for index = 0, many - 1 do
        starts[#starts + 1] = at
        at = at + band_heights[index + 1] + channel
    end
    -- The card ends where the last band's tallest box does.
    local last_top = starts[#starts]
    local last_height = 0
    for _, name in ipairs(bands[many]) do
        local one = heights[name]
        if one > last_height then
            last_height = one
        end
    end
    local body = last_top + last_height
    -- The free notes take their own rows at the card's foot, under every rail.
    local height = body + rails + #free
    local grid = draw_mod.grid_new(height, full)
    local mid_of, bottom_of = {}, {}
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local top = starts[index + 1]
        for _, name in ipairs(band) do
            local span = widths[name]
            local cluster = cluster_of[name]
            if cluster ~= nil then
                grid = rows_rails.flow_container_box(
                    grid, left_of[name], top, span,
                    cluster.title or name, cluster.card or {}, full
                )
            elseif bar_of[name] ~= "" then
                grid = draw_box.flow_bar(grid, left_of[name], top, span, false, full)
            else
                grid = draw_box.flow_node_box(
                    grid, left_of[name], top, span,
                    label_of[name], shape_of[name], rows_of[name], false, full
                )
            end
            -- A note stands under its state's box, inside the band its box stands in:
            -- a transition leaves the box below the last of them.
            local mine = notes_of[name] or {}
            local base = top + heights[name] - #mine
            grid = note_rows.flow_note_plate(grid, mine, left_of[name], base, span, full)
            -- A bar is one row, so the row a line meets it on is the row it draws.
            local mid = top + 1
            if bar_of[name] ~= "" then
                mid = top
            end
            mid_of[name] = mid
            bottom_of[name] = top + heights[name] - 1
        end
    end

    for index = 0, many - 2 do
        local elbow = starts[index + 1] + band_heights[index + 1]
        local head_row = (elbow + channel) - 1
        local arms = draw_mod.flow_arms_new(full)
        local arrows = {}
        for _, edge in ipairs(edges) do
            local name, to = edge.from, edge.to
            if layer[name] == index and layer[to] == index + 1 then
                local from = draw_box.flow_center(left_of[name], widths[name])
                local into = draw_box.flow_center(left_of[to], widths[to])
                local alone = (out_of[name] or 0) == 1 and (into_of[to] or 0) == 1
                local straight = chain and alone
                local bar_from = bar_of[name]
                local bar_to = bar_of[to]
                -- A bar's line is its own run, so a transition leaves it from one
                -- of its cells: the drop a straight chain slides over the target
                -- comes back to the bar.
                local drop = from
                if straight then
                    drop = rows_rails.flow_chain_drop(from, left_of[to], widths[to])
                end
                if bar_from ~= "" then
                    local own = left_of[name]
                    drop = math.min(math.max(drop, own), own + widths[name] - 1)
                end
                local dashed = edge.dashed or false
                local thick = edge.thick or false
                local from_end = edge.from_end or "none"
                local to_end = edge.to_end or "arrow"
                local below = bottom_of[name]
                -- A note's row stands in the cells below a box: a drop on its text
                -- comes back beside it.
                if straight and bar_from == "" then
                    drop = rows_rails.flow_drop_pick(grid, drop, left_of[to], widths[to], below + 1, elbow)
                end
                -- The clamped drop is the bar's own cell, never the target's: a bar
                -- source keeps the head over the box it points at.
                local tip = into
                if straight and bar_from == "" then
                    tip = drop
                end
                if not chain then
                    grid = draw_mod.flow_carve_put(grid, from, below, thick)
                end
                for row = below + 1, elbow - 1 do
                    grid = draw_mod.flow_run_put(grid, drop, row, "│", dashed, false, full, thick)
                end
                -- A bar has no border to keep whole and none to carve: its own row
                -- is the line the transition meets, so the meet cell draws the
                -- mixed junction `╪` where the run leaves or lands.
                if bar_from ~= "" then
                    grid = draw_mod.grid_put(grid, drop, mid_of[name], "╪")
                end
                if bar_to ~= "" then
                    grid = draw_mod.grid_put(grid, tip, mid_of[to], "╪")
                end
                draw_mod.flow_arms_set(arms, drop, "u", dashed, thick)
                draw_mod.flow_arms_set(arms, tip, "d", dashed, thick)
                if drop ~= tip then
                    if tip > drop then
                        draw_mod.flow_arms_set(arms, drop, "r", dashed, thick)
                        draw_mod.flow_arms_set(arms, tip, "l", dashed, thick)
                    else
                        draw_mod.flow_arms_set(arms, drop, "l", dashed, thick)
                        draw_mod.flow_arms_set(arms, tip, "r", dashed, thick)
                    end
                    local lo = math.min(drop, tip)
                    local hi = math.max(drop, tip)
                    for at = lo + 1, hi - 1 do
                        draw_mod.flow_arms_set(arms, at, "l", dashed, thick)
                        draw_mod.flow_arms_set(arms, at, "r", dashed, thick)
                    end
                end
                -- The source end stands in the first cell under the source's border,
                -- where the edge runs straight through it.
                local origin = nil
                if from_end ~= "none" then
                    origin = { at = drop, row = below + 1, kind = from_end }
                end
                arrows[#arrows + 1] = {
                    at = tip,
                    label = edge.label,
                    kind = to_end,
                    origin = origin,
                    dashed = dashed,
                    thick = thick,
                }
            end
        end
        for at = 0, full - 1 do
            local glyph = draw_mod.flow_styled(arms[at + 1])
            if glyph ~= "" then
                grid = draw_mod.grid_put(grid, at, elbow, glyph)
            end
        end
        grid = draw_box.flow_channel_run(grid, arrows, elbow, head_row, full)
        for _, arrow in ipairs(arrows) do
            grid = draw_box.flow_end_put(
                grid, arrow.at, head_row, arrow.kind, "▼", 0, -1, false, full,
                arrow.dashed, arrow.thick
            )
            local origin = arrow.origin
            if origin ~= nil then
                local cell = arms[origin.at + 1]
                if not (cell.l or cell.r) then
                    grid = draw_box.flow_end_put(
                        grid, origin.at, origin.row, origin.kind, "▲", 0, 1, false, full,
                        arrow.dashed, arrow.thick
                    )
                end
            end
        end
        -- A label takes the cells right of its arrowhead, up to whatever stands next
        -- on that row: another arrowhead, a label placed before it, or the card's
        -- edge. A run too short for the text cuts it with `…`.
        local held = {}
        for _, arrow in ipairs(arrows) do
            local label = arrow.label
            if label ~= "" then
                local at = arrow.at + 2
                local room = full - at
                for _, head in ipairs(arrows) do
                    if head.at > at and (head.at - 1 - at) < room then
                        room = head.at - 1 - at
                    end
                end
                for _, cell in ipairs(held) do
                    if cell.from <= at and cell.to > at then
                        room = 0
                    end
                    if cell.from > at and (cell.from - 1 - at) < room then
                        room = cell.from - 1 - at
                    end
                end
                if room > 0 then
                    local shown = core.label_cut(label, room)
                    if core.cell_length(shown) <= room then
                        grid = draw_mod.flow_text(grid, shown, at, head_row, false, full)
                        held[#held + 1] = { from = at, to = at + core.cell_length(shown) }
                    end
                end
            end
        end
    end
    -- The channels: out of the source along its own row as far as the boxes leave it
    -- clear, down into a row of its own when a box stands on that way, beside the
    -- boxes, and left into the target. A tail writes only where no box drew, and a
    -- rail with no such way out of its source is left out of the card rather than
    -- cut through a box to reach its channel.
    local floor_row
    grid, floor_row = rows_tb_channels.flow_tb_channels(
        grid, edges, layer, cluster_of, mid_of, bottom_of, left_of, widths, across, body, full
    )

    grid = note_rows.flow_note_tail(grid, free, floor_row, full)
    local lines = {}
    for index = 0, floor_row + #free - 1 do
        local row = grid[index + 1]
        if row ~= nil then
            lines[#lines + 1] = core.trim_right(table.concat(row))
        end
    end
    if not flip then
        return lines
    end
    local flipped = {}
    for index = #lines, 1, -1 do
        local cells = {}
        for _, char in ipairs(core.clusters(lines[index])) do
            cells[#cells + 1] = draw_mod.flow_vflip(char)
        end
        flipped[#flipped + 1] = table.concat(cells)
    end
    return flipped
end

return {
    flow_rows_tb = flow_rows_tb,
}

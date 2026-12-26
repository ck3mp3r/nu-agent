-- The channels the top-to-bottom rows leave for the rank-skip edges: the tail
-- out of the source, the rail down its own row or beside the boxes, and the head
-- back into the target.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local rows_rails = require("rows-rails")

-- Run the rank-skip edge channels over `grid`, the boxes already drawn, and
-- answer the grid with the rails drawn and the row the free notes start under.
local function flow_tb_channels(grid, edges, layer, cluster_of, mid_of, bottom_of, left_of, widths, across, body, full)
    local drawn = draw_mod.grid_copy(grid)
    local rail = 0
    local floor_row = body
    local owned = {}
    local turn_taken = {}
    local labels = {}
    for _, edge in ipairs(edges) do
        local name, to = edge.from, edge.to
        local dashed = edge.dashed or false
        local thick = edge.thick or false
        local from_end = edge.from_end or "none"
        local to_end = edge.to_end or "arrow"
        -- A container is a wall box to the rails: a rank-skip edge that touches
        -- one is left out of the card rather than routed through its chrome.
        local dropped = cluster_of[name] ~= nil or cluster_of[to] ~= nil
        if not dropped then
            local start = layer[name]
            local stop = layer[to]
            if start == nil or stop == nil or stop == start + 1 then
                dropped = true
            end
        end
        local here, there, out, back, channel_x = 0, 0, 0, 0, 0
        local row_end, turn, turned = 0, -1, false
        if not dropped then
            here = mid_of[name]
            there = mid_of[to]
            out = left_of[name] + widths[name] - 1
            back = left_of[to] + widths[to] - 1
            channel_x = across + 1 + rail * 2
            -- How far along its own row the tail runs: the cells the boxes leave
            -- clear, and nothing else.
            row_end = out
            for at = out + 1, channel_x - 1 do
                if draw_mod.grid_at(drawn, at, here, " ") ~= " " then
                    break
                end
                row_end = at
            end
            -- A box standing in that row leaves the tail the cells before it, and
            -- the one it turns down in has to be clear all the way to the rail's
            -- own row, unclaimed by another rail and free of any label already
            -- placed.
            turned = row_end < (channel_x - 1)
            if turned then
                for at = out + 1, row_end do
                    local clear = true
                    for down = here + 1, floor_row - 1 do
                        if draw_mod.grid_at(drawn, at, down, " ") ~= " " then
                            clear = false
                            break
                        end
                    end
                    if rows_rails.rail_label_crosses(labels, at, here + 1, floor_row) then
                        clear = false
                    end
                    if clear and not core.holds(turn_taken, at) then
                        turn = at
                    end
                end
                -- Neither the row nor a cell of it reaches the channel: the edge is
                -- drawn nowhere rather than over the boxes that block it.
                if turn < 0 then
                    dropped = true
                else
                    turn_taken[#turn_taken + 1] = turn
                end
            end
        end
        if not dropped then
            rail = rail + 1
            local text_row = here
            if turned then
                text_row = floor_row
            end
            local text_from = out
            if turned then
                text_from = turn
            end
            -- A rail into its own source lands its head on the row the text would
            -- take, in the cell past that source's border.
            local free_at = text_from + 1
            if text_row == there and (back + 2) > free_at then
                free_at = back + 2
            end
            local room = channel_x - 1 - free_at
            local text, text_at = "", 0
            if room > 0 and edge.label ~= "" then
                local shown = core.label_cut(edge.label, room)
                local at = channel_x - 1 - core.cell_length(shown)
                local span = core.cell_length(shown)
                -- The cut keeps a character of the text, so a run of one cell comes
                -- back one cell too long. Such a run carries no label.
                if span <= room and at >= free_at
                    and not rows_rails.rail_label_holds(labels, at, text_row, span) then
                    text = shown
                    text_at = at
                    labels[#labels + 1] = { at = at, to = at + span, row = text_row }
                end
            end
            if turned then
                -- A box stands in the row: the tail turns down before it, reaches
                -- the channel along the rail's own row, and climbs beside the boxes.
                local leave = rows_rails.rail_run_tb(
                    grid, owned, labels, out + 1, turn, here, dashed, thick
                )
                grid = leave.grid
                owned = leave.owned
                owned = draw_box.rail_own(owned, turn, here, true, false, false, true, dashed, thick)
                grid = draw_mod.grid_put(grid, turn, here, draw_box.rail_glyph(owned, turn, here))
                for down = here + 1, floor_row - 1 do
                    owned = draw_box.rail_own(owned, turn, down, false, false, true, true, dashed, thick)
                    grid = draw_mod.grid_put(grid, turn, down, draw_box.rail_glyph(owned, turn, down))
                end
                owned = draw_box.rail_own(owned, turn, floor_row, false, true, true, false, dashed, thick)
                grid = draw_mod.grid_put(grid, turn, floor_row, draw_box.rail_glyph(owned, turn, floor_row))
                local along = rows_rails.rail_run_tb(
                    grid, owned, labels, turn + 1, channel_x, floor_row, dashed, thick
                )
                grid = along.grid
                owned = along.owned
                owned = draw_box.rail_own(owned, channel_x, floor_row, true, false, true, false, dashed, thick)
                grid = draw_mod.grid_put(grid, channel_x, floor_row, draw_box.rail_glyph(owned, channel_x, floor_row))
                for down = there + 1, floor_row - 1 do
                    owned = draw_box.rail_own(owned, channel_x, down, false, false, true, true, dashed, thick)
                    grid = draw_mod.grid_put(grid, channel_x, down, draw_box.rail_glyph(owned, channel_x, down))
                end
                owned = draw_box.rail_own(owned, channel_x, there, true, false, false, true, dashed, thick)
                grid = draw_mod.grid_put(grid, channel_x, there, draw_box.rail_glyph(owned, channel_x, there))
                floor_row = floor_row + 1
            else
                -- The row is clear to the channel: the tail joins it where it stands.
                local upward = there < here
                local leave = rows_rails.rail_run_tb(
                    grid, owned, labels, out + 1, channel_x, here, dashed, thick
                )
                grid = leave.grid
                owned = leave.owned
                owned = draw_box.rail_own(
                    owned, channel_x, here, true, false, upward, not upward, dashed, thick
                )
                grid = draw_mod.grid_put(grid, channel_x, here, draw_box.rail_glyph(owned, channel_x, here))
                local lo = math.min(here, there)
                local hi = math.max(here, there)
                for _, down in ipairs(core.nu_range(lo + 1, hi)) do
                    owned = draw_box.rail_own(owned, channel_x, down, false, false, true, true, dashed, thick)
                    grid = draw_mod.grid_put(grid, channel_x, down, draw_box.rail_glyph(owned, channel_x, down))
                end
                owned = draw_box.rail_own(
                    owned, channel_x, there, true, false, not upward, upward, dashed, thick
                )
                grid = draw_mod.grid_put(grid, channel_x, there, draw_box.rail_glyph(owned, channel_x, there))
            end
            -- The target side joins the channel and comes back over the cells the
            -- boxes leave clear, so a sibling standing right of the target keeps its
            -- borders and its label.
            local meet = channel_x
            local reach = channel_x - 1
            while reach > back do
                if draw_mod.grid_at(drawn, reach, there, " ") ~= " " then
                    break
                end
                meet = reach
                reach = reach - 1
            end
            local meet_run = rows_rails.rail_run_tb(grid, owned, labels, meet, channel_x, there, dashed, thick)
            grid = meet_run.grid
            owned = meet_run.owned
            grid = draw_box.flow_end_put(
                grid, back + 1, there, to_end, "◀", 1, 0, false, full, dashed, thick
            )
            -- The source end stands in the first cell past the source's border; a
            -- run that turns there keeps its corner.
            if from_end ~= "none" and turn ~= (out + 1) then
                grid = draw_box.flow_end_put(
                    grid, out + 1, here, from_end, "◀", 1, 0, false, full, dashed, thick
                )
            end
            if text ~= "" then
                grid = draw_mod.flow_text(grid, text, text_at, text_row, false, full)
            end
        end
    end
    return grid, floor_row
end

return {
    flow_tb_channels = flow_tb_channels,
}

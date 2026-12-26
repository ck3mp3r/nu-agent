-- The width ladder: fits a rendered flowchart card to the viewport width, and the
-- flowchart family's render entry point.

local core = require("core")
local parse_mod = require("parse")
local draw_mod = require("draw")
local rows_lr = require("rows-lr")
local rows_tb = require("rows-tb")

-- ─── the width ladder ───────────────────────────────────────────────────────

-- The two standing direction ladders, declared ahead of the container pass that
-- calls them: a container's card runs through them while a card may itself hold
-- a container.
local flow_rows_horizontal
local flow_rows_vertical
local flow_refit
local flow_channel_rungs

-- Whether every row of a layout fits the card. A row is measured in graphemes,
-- the unit the layout places its cells in, and after its trailing blanks drop.
local function flow_rows_fit(rows, width)
    for _, row in ipairs(rows) do
        if core.cell_length(core.trim_right(row)) > width then
            return false
        end
    end
    return true
end

-- The graph record with its note texts cut to the budget.
local function flow_noted_cut(graph, budget)
    local notes = graph.notes or {}
    if #notes == 0 then
        return graph
    end
    local cut = {}
    for index, note in ipairs(notes) do
        local copy = core.copy_of(note)
        copy.text = core.label_cut(note.text, budget)
        cut[index] = copy
    end
    local out = core.copy_of(graph)
    out.notes = cut
    return out
end

-- The same graph with every label, every note text and every container title cut
-- to the budget. A title rides its box's top wall, so it takes the same cut the
-- boxes do when the level has to shrink.
local function flow_relabel(graph, budget)
    local nodes = {}
    for index, node in ipairs(graph.nodes) do
        local copy = core.copy_of(node)
        copy.label = core.label_cut(node.label, budget)
        nodes[index] = copy
    end
    local out = core.copy_of(graph)
    out.nodes = nodes
    out = flow_noted_cut(out, budget)
    local clusters = out.clusters or {}
    if #clusters > 0 then
        local cut = {}
        for index, cluster in ipairs(clusters) do
            local copy = core.copy_of(cluster)
            copy.title = core.label_cut(cluster.title or cluster.id, budget)
            cut[index] = copy
        end
        out.clusters = cut
    end
    return out
end

-- The longest label, container title or note text, in graphemes, the vertical
-- layout may keep and still fit the width. The ladder stops at two cells while
-- that layer still fits and drops to one when it does not.
local function flow_label_budget(graph, width)
    local labels = {}
    for _, node in ipairs(graph.nodes) do
        labels[#labels + 1] = core.cell_length(node.label)
    end
    for _, cluster in ipairs(graph.clusters or {}) do
        labels[#labels + 1] = core.cell_length(cluster.title or cluster.id)
    end
    for _, note in ipairs(graph.notes or {}) do
        labels[#labels + 1] = core.cell_length(note.text)
    end
    local longest = core.largest(labels)
    local budget = math.max(math.min(longest - 1, width), 2)
    while budget > 2 do
        if flow_rows_fit(rows_tb.flow_rows_tb(flow_relabel(graph, budget), false), width) then
            return budget
        end
        budget = budget - 1
    end
    local compact = flow_relabel(graph, 2)
    if flow_rows_fit(rows_tb.flow_rows_tb(compact, false), width) then
        return 2
    end
    return 1
end

-- Every container's card, drawn innermost first: the inner layout runs at the
-- level's budget — the enclosing width minus the walls and padding it spends —
-- through the standing direction ladders. The container's title is cut to that
-- same budget before the box is sized.
local function flow_cluster_cards(graph, width)
    local clusters = graph.clusters or {}
    if #clusters == 0 then
        return graph
    end
    local budget = math.max(width - 6, 2)
    local done = {}
    for _, cluster in ipairs(clusters) do
        local title = core.label_cut(cluster.title or cluster.id, budget)
        local sub = flow_cluster_cards(cluster, budget)
        local dir = cluster.dir or "TB"
        local card = {}
        if #sub.nodes > 0 then
            if dir == "LR" then
                card = flow_rows_horizontal(sub, false, budget)
            elseif dir == "RL" then
                card = flow_rows_horizontal(sub, true, budget)
            elseif dir == "BT" then
                card = flow_rows_vertical(sub, true, budget)
            else
                card = flow_rows_vertical(sub, false, budget)
            end
        end
        local copy = core.copy_of(sub)
        copy.title = title
        copy.card = card
        done[#done + 1] = copy
    end
    local out = core.copy_of(graph)
    out.clusters = done
    return out
end

-- A horizontal flow that cannot fit its card. The channel between two columns is
-- the first thing to go — down the rungs from its own depth to two, one and none;
-- when even the tight row is too wide the whole block turns vertical.
flow_rows_horizontal = function(graph, flip, width, channel)
    if channel == nil then
        channel = draw_mod.FLOW_GUTTER
    end
    for _, gutter in ipairs(flow_channel_rungs(channel)) do
        local rows = rows_lr.flow_rows_lr(graph, flip, gutter)
        if flow_rows_fit(rows, width) then
            return rows
        end
    end
    return flow_rows_vertical(graph, false, width, channel)
end

-- The channel depths the fit ladder tries in turn: the depth the family asked
-- for, then the landed two, one and none.
flow_channel_rungs = function(channel)
    if channel == draw_mod.FLOW_GUTTER then
        return { draw_mod.FLOW_GUTTER, 1, 0 }
    end
    return { channel, draw_mod.FLOW_GUTTER, 1, 0 }
end

-- A vertical flow that cannot fit its card. A mirror keeps every width, so the
-- fit is measured on the rows drawn one way and answers both; a drawing too wide
-- for the card is refitted, and a refitted drawing that still does not fit closes
-- the bands up down the channel rungs. No rung fits only when the bands are wider
-- than the card on their own, so the tightest bands are answered.
flow_rows_vertical = function(graph, flip, width, channel)
    if channel == nil then
        channel = draw_mod.FLOW_GUTTER
    end
    local rows = rows_tb.flow_rows_tb(graph, false, channel)
    if flow_rows_fit(rows, width) then
        if flip then
            return rows_tb.flow_rows_tb(graph, true, channel)
        end
        return rows
    end
    local fitted = flow_refit(graph, width)
    for _, gutter in ipairs(flow_channel_rungs(channel)) do
        local tight = rows_tb.flow_rows_tb(fitted, false, gutter)
        if flow_rows_fit(tight, width) then
            if flip then
                return rows_tb.flow_rows_tb(fitted, true, gutter)
            end
            return tight
        end
    end
    if flip then
        return rows_tb.flow_rows_tb(fitted, true, 0)
    end
    return rows_tb.flow_rows_tb(fitted, false, 0)
end

-- The graph that fits `width`, or the narrowest this ladder can reach. The labels
-- and container titles are cut to the budget the widest layer can keep; a
-- container's card is baked once at the budget it was handed, so an enclosing
-- pass that needs a narrower card re-runs the card pass at each smaller width.
flow_refit = function(graph, width)
    local cut = flow_relabel(graph, flow_label_budget(graph, width))
    if #(cut.clusters or {}) == 0 then
        return cut
    end
    local out = cut
    local at = width
    while at >= 2 do
        local candidate = flow_cluster_cards(cut, at)
        out = candidate
        if flow_rows_fit(rows_tb.flow_rows_tb(candidate, false), width) then
            return candidate
        end
        at = at - 1
    end
    return out
end

-- One card line as it prints: the blanks after the last drawn cell dropped, and
-- the line cut to the card's width when even the tightest drawing stands wider
-- than the card.
local function flow_line_fit(line, width)
    if width < 1 then
        return ""
    end
    local drawn = core.trim_right(line)
    if core.cell_length(drawn) <= width then
        return drawn
    end
    return core.trim_right(core.cell_slice(drawn, 1, width))
end

-- The card for a flowchart-family block: the direction's layered layout, its
-- mirror for the direction that flows the other way, the width ladder when the
-- drawing does not fit, and the verbatim source for a block this renderer does
-- not accept.
local function render_flowchart(content, width)
    local ok, parsed = pcall(parse_mod.parse_flowchart, content)
    if not ok then
        return core.fallback_card(content, width)
    end
    local graph = flow_cluster_cards(parsed, width)
    local dir = graph.dir
    local rows
    if dir == "LR" then
        rows = flow_rows_horizontal(graph, false, width)
    elseif dir == "RL" then
        rows = flow_rows_horizontal(graph, true, width)
    elseif dir == "TB" then
        rows = flow_rows_vertical(graph, false, width)
    else
        rows = flow_rows_vertical(graph, true, width)
    end
    local out = {}
    for index, row in ipairs(rows) do
        out[index] = flow_line_fit(row, width)
    end
    return table.concat(out, "\n")
end

return {
    flow_rows_fit = flow_rows_fit,
    flow_cluster_cards = flow_cluster_cards,
    flow_line_fit = flow_line_fit,
    render_flowchart = render_flowchart,
}

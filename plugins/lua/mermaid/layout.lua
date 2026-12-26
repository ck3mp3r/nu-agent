-- Layout: the layer and column assignment of a flowchart graph.

-- ─── layout ─────────────────────────────────────────────────────────────────

-- The layer of every node: the longest path into it from a root. A back edge is
-- found by depth-first colouring and dropped before the walk, so a cycle layers
-- like the chain it contains instead of growing without bound.
local function flow_layers(names, edges)
    local succ = {}
    local known = {}
    for _, name in ipairs(names) do
        succ[name] = {}
        known[name] = true
    end
    local pairs_of = {}
    for _, edge in ipairs(edges) do
        if known[edge.from] and known[edge.to] then
            local at = #pairs_of
            local steps = succ[edge.from]
            steps[#steps + 1] = { to = edge.to, at = at }
            pairs_of[#pairs_of + 1] = { from = edge.from, to = edge.to }
        end
    end

    -- Depth-first colouring: an edge into a grey node closes a cycle.
    local color = {}
    for _, name in ipairs(names) do
        color[name] = 0
    end
    local back = {}
    for _, start in ipairs(names) do
        if color[start] == 0 then
            color[start] = 1
            local stack = { start }
            while #stack > 0 do
                local here = stack[#stack]
                local steps = succ[here] or {}
                local pick = -1
                for index = 1, #steps do
                    if pick < 0 and color[steps[index].to] == 0 then
                        pick = index
                    end
                end
                if pick >= 0 then
                    local next_name = steps[pick].to
                    color[next_name] = 1
                    stack[#stack + 1] = next_name
                else
                    for _, step in ipairs(steps) do
                        if color[step.to] == 1 then
                            back[step.at] = true
                        end
                    end
                    color[here] = 2
                    table.remove(stack)
                end
            end
        end
    end

    -- The remaining graph is acyclic: walk it in rank order and relax.
    local indeg = {}
    for _, name in ipairs(names) do
        indeg[name] = 0
    end
    local forward = {}
    for at = 0, #pairs_of - 1 do
        if not back[at] then
            local pair = pairs_of[at + 1]
            forward[#forward + 1] = pair
            indeg[pair.to] = indeg[pair.to] + 1
        end
    end
    local layer = {}
    for _, name in ipairs(names) do
        layer[name] = 0
    end
    local queue = {}
    for _, name in ipairs(names) do
        if indeg[name] == 0 then
            queue[#queue + 1] = name
        end
    end
    local head = 1
    while head <= #queue do
        local here = queue[head]
        head = head + 1
        for _, pair in ipairs(forward) do
            if pair.from == here then
                local to = pair.to
                local depth = layer[here] + 1
                if depth > layer[to] then
                    layer[to] = depth
                end
                local left = indeg[to] - 1
                indeg[to] = left
                if left == 0 then
                    queue[#queue + 1] = to
                end
            end
        end
    end
    return layer
end

-- The nodes of each layer, in the order the block first named them.
local function flow_columns(names, layer)
    local deepest = 0
    for _, name in ipairs(names) do
        if layer[name] > deepest then
            deepest = layer[name]
        end
    end
    local bands = {}
    for at = 0, deepest do
        local band = {}
        for _, name in ipairs(names) do
            if layer[name] == at then
                band[#band + 1] = name
            end
        end
        bands[#bands + 1] = band
    end
    return bands
end

return {
    flow_layers = flow_layers,
    flow_columns = flow_columns,
}

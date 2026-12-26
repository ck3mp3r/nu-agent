-- Container groups: the claims, owners and the `flow_group_of` builder.

local core = require("core")
local graph_mod = require("graph")
local containers_mod = require("containers")

-- Every claim a tree makes on an id: the scope that names it, and the physical
-- line of the statement that names it. A container header claims its own id for
-- the scope that holds the header, so a container id is never claimable as a
-- member by an edge endpoint.
local function flow_claims_of(state, tree, key, containers)
    local out = {}
    for _, entry in ipairs(tree.own) do
        for _, id in ipairs(containers_mod.flow_ids_of(state, key, entry.statement)) do
            if not core.holds(containers, id) then
                out[#out + 1] = { line = entry.line, id = id, key = key }
            end
        end
    end
    for _, child in ipairs(tree.children) do
        out[#out + 1] = { line = child.line, id = child.id, key = key }
        for _, one in ipairs(flow_claims_of(state, child, child.id, containers)) do
            out[#out + 1] = one
        end
    end
    return out
end

-- The scope each id belongs to: the scope whose statement names it first in the
-- block, and the scope holding the header for a container id. An id a container
-- names first is a member of that container even when an enclosing scope names it
-- too; the later mention is a boundary-edge endpoint.
local function flow_owners_of(state, tree)
    local containers = {}
    for _, entry in ipairs(containers_mod.flow_tree_ids(tree)) do
        containers[#containers + 1] = entry.id
    end
    local claims = flow_claims_of(state, tree, "", containers)
    local order = {}
    for index = 1, #claims do
        order[index] = index
    end
    table.sort(order, function(left, right)
        local a = claims[left]
        local b = claims[right]
        if a.line == b.line then
            return left < right
        end
        return a.line < b.line
    end)
    local owners = {}
    for _, index in ipairs(order) do
        local claim = claims[index]
        if owners[claim.id] == nil then
            owners[claim.id] = claim.key
        end
    end
    return owners
end

-- One scope's graph: the ids it owns (first mention wins, see `flow_owners_of`)
-- plus its child containers, whose ids enter the node set as super-nodes. An
-- edge that names an id an enclosing scope owns leaves the scope with its `up`
-- edges; an edge that names an id a child owns anchors at that child's wall; an
-- edge whose two ends one child scope owns is handed down and drawn inside that
-- wall; an edge whose two ends belong to other scopes is spilled up until it
-- reaches the deepest scope holding both ends. The outermost scope that declares
-- no node at all throws, naming the block's header line.
local function flow_group_of(state, family, dir, group, inner, key, owners, restated, header_line)
    local plain = graph_mod.flow_graph_of(state, family, key, group.own or {})
    local notes = plain.notes or {}
    local scopes = {}
    for _, child in ipairs(group.children or {}) do
        scopes[#scopes + 1] = { id = child.id, keys = containers_mod.flow_scope_keys(child) }
    end
    local below = {}
    for _, scope in ipairs(scopes) do
        for _, one in ipairs(scope.keys) do
            below[#below + 1] = one
        end
    end
    -- Every scope a child owns, and the edges whose two ends belong to one of
    -- them. A member-to-member edge restated outside its wall belongs inside, so
    -- each such edge is handed down to the child that owns both of its ends.
    local hand = {}
    for _, scope in ipairs(scopes) do
        local mine = {}
        for _, edge in ipairs(core.joined(plain.edges, restated)) do
            local of = owners[edge.from] or key
            local ot = owners[edge.to] or key
            if of == ot and core.holds(scope.keys, of) then
                mine[#mine + 1] = edge
            end
        end
        hand[scope.id] = mine
    end
    local clusters = {}
    local ups = {}
    for _, child in ipairs(group.children or {}) do
        local child_dir = dir
        if child.dir ~= nil and child.dir ~= "" then
            child_dir = child.dir
        end
        local sub = flow_group_of(
            state,
            family,
            child_dir,
            { own = child.own, children = child.children },
            true,
            child.id,
            owners,
            hand[child.id] or {},
            header_line
        )
        local title = child.title
        if title == nil or title == "" then
            title = child.id
        end
        clusters[#clusters + 1] = graph_mod.flow_noted({
            id = child.id,
            title = title,
            dir = child_dir,
            state = state,
            nodes = sub.nodes,
            edges = sub.edges,
            clusters = sub.clusters,
        }, sub.notes or {})
        ups[#ups + 1] = sub.up
    end
    -- An edge a child spilled whose two ends one deeper scope holds belongs inside
    -- that scope's wall: it joins that cluster's edges instead of lifting here.
    local spilled = {}
    for _, up in ipairs(ups) do
        for _, edge in ipairs(up) do
            spilled[#spilled + 1] = edge
        end
    end
    local carried_up, echo = {}, {}
    for _, edge in ipairs(spilled) do
        local of = owners[edge.from] or key
        local ot = owners[edge.to] or key
        if of == ot and of ~= key and core.holds(below, of) then
            for _, cluster in ipairs(clusters) do
                if cluster.id == of then
                    cluster.edges[#cluster.edges + 1] = {
                        from = edge.from,
                        to = edge.to,
                        label = edge.label,
                        dashed = edge.dashed or false,
                        thick = edge.thick or false,
                        from_end = edge.from_end or "none",
                        to_end = edge.to_end or "arrow",
                    }
                end
            end
        else
            carried_up[#carried_up + 1] = edge
            -- An edge this scope owns is drawn in its card here: it is spent, so
            -- it is not echoed on, where an enclosing scope would append it again.
            if not (of == key and ot == key) then
                echo[#echo + 1] = edge
            end
        end
    end

    -- ─── the scope's own edges and nodes ───
    local holder = {}
    for _, cluster in ipairs(clusters) do
        for _, name in ipairs(containers_mod.flow_deep_names(cluster)) do
            holder[name] = cluster.id
        end
    end
    local internal, spill = {}, {}
    for _, edge in ipairs(plain.edges) do
        local of = owners[edge.from] or key
        local ot = owners[edge.to] or key
        -- The edge's two ends are one child scope's: it is drawn inside that wall,
        -- so it neither lifts to a self-edge here nor spills outward.
        if not (of == ot and core.holds(below, of)) then
            -- An end this scope does not own and no child holds belongs to another
            -- scope: the edge leaves this card and lives at the deepest scope
            -- holding both ends, where it anchors at the walls it crosses.
            local outside = ((of ~= key) and not core.holds(below, of))
                or ((ot ~= key) and not core.holds(below, ot))
            if outside then
                spill[#spill + 1] = edge
            else
                internal[#internal + 1] = edge
            end
        end
    end
    -- A restated edge this scope owns is internal here; one a deeper scope owns
    -- was already handed further down the tree and is not drawn at this level.
    local kept = {}
    for _, edge in ipairs(restated) do
        local of = owners[edge.from] or key
        local ot = owners[edge.to] or key
        if of == key and ot == key then
            kept[#kept + 1] = edge
        end
    end
    local spread = core.joined(core.joined(internal, carried_up), kept)
    local edges = {}
    for _, edge in ipairs(spread) do
        edges[#edges + 1] = {
            from = holder[edge.from] or edge.from,
            to = holder[edge.to] or edge.to,
            label = edge.label,
            dashed = edge.dashed or false,
            thick = edge.thick or false,
            from_end = edge.from_end or "none",
            to_end = edge.to_end or "arrow",
        }
    end
    local up = {}
    if inner then
        for _, edge in ipairs(spill) do
            up[#up + 1] = edge
        end
        for _, edge in ipairs(echo) do
            up[#up + 1] = edge
        end
    end
    local names = {}
    for _, name in ipairs(plain.nodes) do
        if (owners[name] or key) == key then
            names[#names + 1] = name
        end
    end
    for _, cluster in ipairs(clusters) do
        if not core.holds(names, cluster.id) then
            names[#names + 1] = cluster.id
        end
    end
    if #names == 0 then
        if inner then
            return graph_mod.flow_noted({ nodes = {}, edges = {}, clusters = {}, up = up }, notes)
        end
        error(string.format("  line %d\n  why: no nodes declared", header_line), 0)
    end
    -- The labels this scope's own nodes carry, read the way the family's flat pass
    -- reads them: a state diagram's markers show their glyphs, and a member keeps
    -- the bracket shape and the bar its scope declared for it.
    local shown_of, shape_of, bar_of = {}, {}, {}
    for _, node in ipairs(graph_mod.flow_labelled(
        state,
        plain.nodes,
        plain.named,
        plain.shaped or {},
        plain.barred or {}
    )) do
        shown_of[node.name] = node.label
        shape_of[node.name] = node.shape
        bar_of[node.name] = node.bar
    end
    local labelled = {}
    for _, name in ipairs(names) do
        local cluster = nil
        for _, one in ipairs(clusters) do
            if one.id == name then
                cluster = one
                break
            end
        end
        local shown = shown_of[name] or name
        if cluster ~= nil then
            shown = cluster.title
        end
        labelled[#labelled + 1] = {
            name = name,
            label = shown,
            shape = shape_of[name] or "",
            bar = bar_of[name] or "",
        }
    end
    return graph_mod.flow_noted({ nodes = labelled, edges = edges, clusters = clusters, up = up }, notes)
end

return {
    flow_owners_of = flow_owners_of,
    flow_group_of = flow_group_of,
}

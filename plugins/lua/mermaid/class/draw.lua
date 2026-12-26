-- The class scope graph and the card `render_class` draws.

local core = require("core")
local ladder = require("ladder")
local rows_tb = require("rows-tb")

-- The scope key of the namespace frames one class stands under: the open
-- namespace ids joined by `/`, and empty where the block stands at the root.
local class_scope_key

class_scope_key = function(frames)
    local ids = {}
    for _, one in ipairs(frames) do
        if one.kind == "namespace" then
            ids[#ids + 1] = one.id
        end
    end
    return table.concat(ids, "/")
end

-- The chain of namespace ids a class stands in: its scope split into the ids
-- each level names, and nothing for a class the block draws at the root.
local function class_chain_of(name, nodes)
    local held = nil
    for _, one in ipairs(nodes) do
        if one.name == name then
            held = one
            break
        end
    end
    if held == nil then
        return {}
    end
    if held.scope == "" then
        return {}
    end
    return core.split_row(held.scope, "/")
end

-- How deep the scope two chains share reaches: the count of leading namespace
-- ids they have in common.
local function class_shared_depth(one, two)
    local most = math.min(#one, #two)
    local at = 0
    while at < most do
        if one[at + 1] ~= two[at + 1] then
            break
        end
        at = at + 1
    end
    return at
end

-- The id one relation end carries at a scope: the node's own id where its scope
-- is that scope, and the child namespace's id where the node stands below it.
local function class_lifted(name, chain, depth)
    if #chain == depth then
        return name
    end
    return chain[depth + 1]
end

-- One scope's record: its own class boxes, then the namespaces it holds in
-- declaration order, the edges and the notes it owns, and the records of the
-- namespaces nested in it. A scope carrying no note leaves the field out, so a
-- block without one reads as it always did.
local function class_scope_of(key, spaces, nodes, edges, notes)
    local shown = {}
    for _, one in ipairs(nodes) do
        if one.scope == key then
            local copy = core.copy_of(one)
            copy.scope = nil
            shown[#shown + 1] = copy
        end
    end
    local kids = {}
    for _, one in ipairs(spaces) do
        local parent = {}
        for index = 1, #one.path - 1 do
            parent[index] = one.path[index]
        end
        if table.concat(parent, "/") == key then
            kids[#kids + 1] = one
        end
    end
    for _, one in ipairs(kids) do
        shown[#shown + 1] = {
            name = one.id,
            label = one.title,
            shape = "",
            bar = "",
            rows = {},
        }
    end
    local below = {}
    for _, one in ipairs(kids) do
        local sub = class_scope_of(table.concat(one.path, "/"), spaces, nodes, edges, notes)
        local held = {
            id = one.id,
            title = one.title,
            dir = "TB",
            state = false,
            nodes = sub.nodes,
            edges = sub.edges,
            clusters = sub.clusters,
        }
        if sub.notes ~= nil and #sub.notes > 0 then
            held.notes = sub.notes
        end
        below[#below + 1] = held
    end
    local mine = {}
    for _, one in ipairs(edges) do
        if table.concat(one.chain, "/") == key then
            mine[#mine + 1] = one.edge
        end
    end
    local held_notes = {}
    for _, one in ipairs(notes) do
        if table.concat(one.chain, "/") == key then
            held_notes[#held_notes + 1] = one.note
        end
    end
    local held = { nodes = shown, edges = mine, clusters = below }
    if #held_notes > 0 then
        held.notes = held_notes
    end
    return held
end

-- The card for a class block: the namespace cards baked, the layered vertical
-- card the graph draws, every line held to the width when the drawing stands
-- wider, and the verbatim source for a block this renderer does not accept.
local function render_class(content, width)
    local class_parse = require("class.parse")
    local ok, parsed = pcall(class_parse.parse_class, content)
    if not ok then
        return core.fallback_card(content, width)
    end
    local graph = ladder.flow_cluster_cards(parsed, width)
    local rows = rows_tb.flow_rows_tb(graph, false)
    local out = {}
    for index, row in ipairs(rows) do
        out[index] = ladder.flow_line_fit(row, width)
    end
    return table.concat(out, "\n")
end

return {
    class_scope_key = class_scope_key,
    class_chain_of = class_chain_of,
    class_shared_depth = class_shared_depth,
    class_lifted = class_lifted,
    class_scope_of = class_scope_of,
    render_class = render_class,
}

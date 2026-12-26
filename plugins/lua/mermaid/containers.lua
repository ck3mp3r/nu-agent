-- Containers: the flow directions and the tree readers that pair scope lines
-- by their `end`.

local core = require("core")
local endpoints = require("endpoints")
local edge_mod = require("edge")
local grammar = require("grammar")
local graph_mod = require("graph")

-- ─── containers ─────────────────────────────────────────────────────────────

-- The directions a flowchart header may name. A header that omits one flows top
-- to bottom, which is mermaid's own default.
local FLOW_DIRECTIONS = { "LR", "RL", "TB", "BT" }

-- One container header: its id and the title a bracket names (quotes stripped),
-- or nil for a statement that opens no container.
local function flow_container_of(statement)
    local id, rest = statement:match("^subgraph%s+([A-Za-z0-9_.%-]+)(.*)$")
    if id == nil then
        return nil
    end
    local raw = ""
    if rest ~= "" then
        local title = rest:match("^%s*%[([^%]]*)%]$")
        if title == nil then
            return nil
        end
        raw = core.trim(title)
    end
    local quoted = #raw > 1 and raw:sub(1, 1) == "\"" and raw:sub(-1) == "\""
    if quoted then
        raw = raw:sub(2, #raw - 1)
    end
    return { id = id, title = raw }
end

-- Whether a statement is a styling line the family accepts and ignores.
local function flow_style_of(statement)
    return statement:sub(1, 6) == "style " or statement:sub(1, 9) == "classDef "
end

-- The direction a `direction` line names, or nil for any other statement. An
-- argument outside the four names is not a direction line: it reads as a plain
-- statement and is unaccepted.
local function flow_direction_of(statement)
    local dir = statement:match("^direction%s+(%S+)$")
    if dir == nil then
        return nil
    end
    local named = dir:upper()
    if not core.holds(FLOW_DIRECTIONS, named) then
        return nil
    end
    return named
end

-- The statements of a block as a tree of scopes: the root's own statements and
-- its nested containers. A flowchart pairs a `subgraph` header with `end`; a state
-- diagram pairs a `state <id> {` header with `}`. A block whose container grammar
-- is not well formed throws: a close token with no open container, an unclosed
-- container, a `direction` line outside a container, an unknown `direction`
-- argument. Every entry carries the statement the block wrote and its physical
-- line, so a reject names both; an unclosed scope names the opener it was handed.
local function flow_tree_read(state, statements, at, inner, opener)
    local total = #statements
    local own, children = {}, {}
    local dir = ""
    local index = at
    while index <= total do
        local entry = statements[index]
        local statement = entry.statement
        local line = entry.line
        local head = nil
        if state then
            head = grammar.flow_composite_of(statement)
        else
            head = flow_container_of(statement)
        end
        if head ~= nil then
            local sub = flow_tree_read(state, statements, index + 1, true, entry)
            children[#children + 1] = {
                id = head.id,
                title = state and "" or head.title,
                line = line,
                dir = sub.dir,
                own = sub.own,
                children = sub.children,
            }
            index = sub.next
        else
            local shut = state and grammar.flow_composite_end(statement) or (statement == "end")
            if shut then
                if not inner then
                    local scope = state and "composite state" or "subgraph"
                    error(string.format(
                        "  line %d: %s\n  why: no %s to close",
                        line, statement, scope
                    ), 0)
                end
                return { own = own, children = children, dir = dir, next = index + 1 }
            end
            local skipped = false
            if not state then
                if flow_style_of(statement) then
                    skipped = true
                else
                    local named = flow_direction_of(statement)
                    if named ~= nil then
                        if not inner then
                            error(string.format(
                                "  line %d: %s\n  why: direction outside a subgraph",
                                line, statement
                            ), 0)
                        end
                        dir = named
                        skipped = true
                    elseif statement:sub(1, 10) == "direction " then
                        error(string.format(
                            "  line %d: %s\n  why: unknown direction",
                            line, statement
                        ), 0)
                    end
                end
            end
            if skipped then
                index = index + 1
            else
                own[#own + 1] = entry
                index = index + 1
            end
        end
    end
    if inner then
        local scope = state and "composite state" or "subgraph"
        error(string.format(
            "  line %d: %s\n  why: %s never closed",
            opener.line, opener.statement, scope
        ), 0)
    end
    return { own = own, children = children, dir = dir, next = index }
end

-- Every container id a tree opens, at any depth, beside the physical line of the
-- statement that opened it.
local function flow_tree_ids(tree)
    local out = {}
    for _, child in ipairs(tree.children) do
        out[#out + 1] = { id = child.id, line = child.line }
        for _, one in ipairs(flow_tree_ids(child)) do
            out[#out + 1] = one
        end
    end
    return out
end

-- Every scope key a container's subtree holds: its own id and its descendants'.
local function flow_scope_keys(node)
    local out = { node.id }
    for _, child in ipairs(node.children or {}) do
        for _, key in ipairs(flow_scope_keys(child)) do
            out[#out + 1] = key
        end
    end
    return out
end

-- Every id a tree declares as a bare node, at any depth, beside the physical line
-- of the statement that declared it. A flowchart's `&` list declares every
-- member, and a state diagram's alias and description lines name their node in
-- words, so the node the `declared` marker carries enters here too.
local function flow_tree_bare(state, tree)
    local out = {}
    for _, entry in ipairs(tree.own) do
        local statement = entry.statement
        local line = entry.line
        local nodes = endpoints.flow_nodes_of(state, statement)
        for _, node in ipairs(nodes or {}) do
            out[#out + 1] = { id = node.id, line = line }
        end
        if state then
            local prepared = graph_mod.flow_prepared_of(state, "", statement)
            local declared = nil
            if prepared ~= nil then
                declared = prepared.declared
            end
            if declared ~= nil then
                out[#out + 1] = { id = declared.id, line = line }
            end
        end
    end
    for _, child in ipairs(tree.children) do
        for _, one in ipairs(flow_tree_bare(state, child)) do
            out[#out + 1] = one
        end
    end
    return out
end

-- The statement tree of a block, with the id rules checked: no container id may
-- open twice, and no container id may also be declared a member. A block that
-- breaks one of them throws, naming the line that did.
local function flow_tree_of(state, statements)
    local tree = flow_tree_read(state, statements, 1, false, {})
    local opened = {}
    for _, entry in ipairs(flow_tree_ids(tree)) do
        if core.holds(opened, entry.id) then
            error(string.format(
                "  line %d: %s\n  why: container declared twice",
                entry.line, entry.id
            ), 0)
        end
        opened[#opened + 1] = entry.id
    end
    for _, entry in ipairs(flow_tree_bare(state, tree)) do
        if core.holds(opened, entry.id) then
            error(string.format(
                "  line %d: %s\n  why: container id declared as a member",
                entry.line, entry.id
            ), 0)
        end
    end
    return { own = tree.own, children = tree.children }
end

-- Every node id a container record holds, at any depth.
local function flow_deep_names(cluster)
    local out = {}
    for _, node in ipairs(cluster.nodes) do
        out[#out + 1] = node.name
    end
    for _, child in ipairs(cluster.clusters or {}) do
        out[#out + 1] = child.id
        for _, name in ipairs(flow_deep_names(child)) do
            out[#out + 1] = name
        end
    end
    return out
end

-- The ids a statement names: the endpoints of its edges, or the node it declares.
-- The statement is prepared the way the graph reader prepares it, so the ids a
-- state diagram's `[*]` markers and colon labels claim are the ids the picture
-- draws.
local function flow_ids_of(state, scope, statement)
    local prepared = graph_mod.flow_prepared_of(state, scope, statement)
    if prepared == nil then
        return {}
    end
    local text = prepared.text
    local read = edge_mod.flow_edges_of(text, state)
    local out = {}
    if read ~= nil then
        for _, pair in ipairs(read) do
            out[#out + 1] = pair.from
            out[#out + 1] = pair.to
        end
        return out
    end
    local nodes = endpoints.flow_nodes_of(state, text)
    if nodes == nil then
        return {}
    end
    for _, node in ipairs(nodes) do
        out[#out + 1] = node.id
    end
    return out
end

return {
    flow_tree_ids = flow_tree_ids,
    flow_scope_keys = flow_scope_keys,
    flow_tree_of = flow_tree_of,
    flow_deep_names = flow_deep_names,
    flow_ids_of = flow_ids_of,
    FLOW_DIRECTIONS = FLOW_DIRECTIONS,
}

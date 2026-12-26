-- Graph assembly: the prepared statements, the label split, and the flowchart
-- graph record.

local endpoints = require("endpoints")
local edge_mod = require("edge")
local grammar = require("grammar")

-- ─── graph assembly ─────────────────────────────────────────────────────────

-- One statement prepared for the graph reader: the text its endpoints are read
-- from — a state diagram's colon label split off, then its `[*]` markers named in
-- `scope` — the label that split found, and whether it found one. A state
-- statement that declares its node in words answers the node itself in
-- `declared`, with the text its id; one that annotates a state answers the note
-- itself, declaring no node. nil answers a statement the dialect does not accept.
local function flow_prepared_of(state, scope, statement)
    -- The `--` concurrency separator splits a scope into parallel regions this
    -- renderer does not draw; the statement is unaccepted, so the block rejects.
    if state and statement == "--" then
        return nil
    end
    local note = nil
    if state then
        note = grammar.flow_note_of(statement)
    end
    if note ~= nil then
        return { text = "", label = "", split = false, declared = nil, note = note }
    end
    local declared = nil
    if state then
        declared = grammar.flow_declared_of(statement)
    end
    if declared ~= nil then
        return { text = declared.id, label = "", split = false, declared = declared }
    end
    local split = nil
    if state then
        split = grammar.flow_label_split(state, scope, statement)
    end
    local text = statement
    if split ~= nil then
        text = split.edges
    end
    local marked = grammar.flow_mark_state(state, scope, text)
    if marked == nil then
        return nil
    end
    return {
        text = marked,
        label = split ~= nil and split.label or "",
        split = split ~= nil,
        declared = nil,
    }
end

-- A graph record carrying its notes, or the record alone when the block carried
-- none: the empty case stays out of the data, so a card without notes is the
-- record it always was.
local function flow_noted(graph, notes)
    if #notes == 0 then
        return graph
    end
    graph.notes = notes
    return graph
end

-- The labels, shapes and bars a graph's nodes carry: the name a bracket gave, the
-- pseudo-state glyphs a state diagram shows, or the id itself, beside the shape
-- the id's bracket draws and the bar an annotation declared for it.
local function flow_labelled(state, nodes, named, shaped, barred)
    local out = {}
    for _, name in ipairs(nodes) do
        local label = named[name] or ""
        local pseudo = grammar.flow_pseudo_kind(name)
        local shown = label
        if label == "" then
            if state and pseudo == "__start" then
                shown = grammar.STATE_START
            elseif state and pseudo == "__final" then
                shown = grammar.STATE_FINAL
            else
                shown = name
            end
        end
        out[#out + 1] = {
            name = name,
            label = shown,
            shape = shaped[name] or "",
            bar = barred[name] or "",
        }
    end
    return out
end

-- The statements of one scope as a plain graph: the ids it names in first-seen
-- order, the labels they carry, the shape each id's bracket draws, the bar an
-- annotation declares for an id, its edges, and the notes the block attaches to
-- its states. A statement this renderer does not accept throws, carrying the
-- statement, the physical line that wrote it, and the family the block declared.
local function flow_graph_of(state, family, scope, entries)
    local nodes = {}
    local seen = {}
    local named, shaped, barred = {}, {}, {}
    local notes, edges = {}, {}

    local function add_node(name)
        if not seen[name] then
            seen[name] = true
            nodes[#nodes + 1] = name
        end
    end

    for _, entry in ipairs(entries) do
        local statement = entry.statement
        local line = entry.line
        local prepared = flow_prepared_of(state, scope, statement)
        if prepared == nil then
            error(string.format(
                "  line %d: %s\n  why: not a recognizable %s statement",
                line, statement, family
            ), 0)
        end
        if prepared.note ~= nil then
            notes[#notes + 1] = prepared.note
        else
            local marked = prepared.text
            local declared = prepared.declared
            local read = nil
            if declared == nil then
                read = edge_mod.flow_edges_of(marked, state)
            end
            if read ~= nil then
                for _, pair in ipairs(read) do
                    local from = pair.from
                    local to = pair.to
                    if not state and from == to then
                        error(string.format(
                            "  line %d: %s\n  why: the edge connects %s to itself",
                            line, statement, from
                        ), 0)
                    end
                    local label = pair.label
                    if prepared.split then
                        label = prepared.label
                    end
                    add_node(from)
                    add_node(to)
                    if pair.from_label ~= "" then
                        named[from] = pair.from_label
                    end
                    if pair.to_label ~= "" then
                        named[to] = pair.to_label
                    end
                    if pair.from_shape ~= "" then
                        shaped[from] = pair.from_shape
                    end
                    if pair.to_shape ~= "" then
                        shaped[to] = pair.to_shape
                    end
                    edges[#edges + 1] = {
                        from = from,
                        to = to,
                        label = label,
                        dashed = pair.dashed or false,
                        thick = pair.thick or false,
                        from_end = pair.from_end or "none",
                        to_end = pair.to_end or "arrow",
                    }
                end
            else
                local declared_nodes = nil
                if declared == nil then
                    declared_nodes = endpoints.flow_nodes_of(state, marked)
                else
                    declared_nodes = { declared }
                end
                if declared_nodes == nil or #declared_nodes == 0 then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                for _, node in ipairs(declared_nodes) do
                    add_node(node.id)
                    if node.label ~= "" then
                        named[node.id] = node.label
                    end
                    local node_shape = node.shape or ""
                    if node_shape ~= "" then
                        shaped[node.id] = node_shape
                    end
                    local node_bar = node.bar or ""
                    if node_bar ~= "" then
                        barred[node.id] = node_bar
                    end
                end
            end
        end
    end
    return flow_noted({
        nodes = nodes,
        named = named,
        shaped = shaped,
        barred = barred,
        edges = edges,
    }, notes)
end

return {
    flow_prepared_of = flow_prepared_of,
    flow_noted = flow_noted,
    flow_labelled = flow_labelled,
    flow_graph_of = flow_graph_of,
}

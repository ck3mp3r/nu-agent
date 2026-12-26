-- The c4 family: the c4 parse and its card.

local core = require("core")
local parse_mod = require("parse")
local rows_tb = require("rows-tb")
local ladder = require("ladder")

local parse_c4, render_c4 = (function()
    -- The box keywords the family draws.
    local C4_NODES = {
        "Person",
        "System",
        "SystemDb",
        "SystemQueue",
        "Container",
        "ContainerDb",
        "ContainerQueue",
    }

    -- The container keywords a boundary block opens with.
    local C4_BOUNDARIES = { "System_Boundary", "Enterprise_Boundary", "Container_Boundary" }

    -- The five headers the family reads.
    local C4_HEADERS = { "C4Context", "C4Container", "C4Component", "C4Dynamic", "C4Deployment" }

    -- The relation forms: the keywords and the ends and side anchors each names.
    local C4_RELATIONS = {
        { kw = "Rel", from_end = "none", to_end = "arrow", from_side = "", to_side = "" },
        { kw = "BiRel", from_end = "arrow", to_end = "arrow", from_side = "", to_side = "" },
        { kw = "Rel_R", from_end = "none", to_end = "arrow", from_side = "R", to_side = "" },
        { kw = "Rel_L", from_end = "none", to_end = "arrow", from_side = "L", to_side = "" },
        { kw = "Rel_B", from_end = "none", to_end = "arrow", from_side = "", to_side = "B" },
        { kw = "Rel_D", from_end = "none", to_end = "arrow", from_side = "", to_side = "B" },
    }

    -- A label as the card shows it: trimmed, and the quotes a quoted argument wraps
    -- stripped.
    local function c4_label(text)
        local written = core.trim(text)
        local span = core.cell_length(written)
        if span > 1 and written:sub(1, 1) == '"' and written:sub(-1) == '"' then
            return core.cell_slice(written, 2, span - 1)
        end
        return written
    end

    -- The arguments a call statement carries: split on the commas that stand
    -- outside its quotes, each trimmed. `nil` answers a statement that is no call.
    local function c4_args_of(statement)
        local kw, args = statement:match("^([A-Za-z_][A-Za-z0-9_]*)%s*%((.*)%)%s*$")
        if kw == nil then
            return nil
        end
        local out = {}
        local held = ""
        local quoted = false
        for _, ch in ipairs(core.clusters(args)) do
            if ch == '"' then
                quoted = not quoted
                held = held .. ch
            elseif ch == "," and not quoted then
                out[#out + 1] = core.trim(held)
                held = ""
            else
                held = held .. ch
            end
        end
        if held ~= "" or #out > 0 then
            out[#out + 1] = core.trim(held)
        end
        return { kw = kw, args = out }
    end

    -- The node record one C4 box statement declares, or `nil` for a statement that
    -- names no box this renderer draws. The box is titled with its alias and its
    -- rows carry the label, then the `tech` of a `Container` form, then the
    -- description — an argument the statement leaves out keeps its row out.
    local function c4_node_of(statement)
        local call = c4_args_of(statement)
        if call == nil then
            return nil
        end
        local kw = call.kw
        local base = kw
        if #kw >= 4 and kw:sub(-4) == "_Ext" then
            base = kw:sub(1, #kw - 4)
        end
        if not core.holds(C4_NODES, base) then
            return nil
        end
        local args = call.args
        if #args < 2 then
            return nil
        end
        local alias = c4_label(args[1])
        if alias == "" then
            return nil
        end
        local labelled = c4_label(args[2])
        local container = base:sub(1, 9) == "Container"
        local tech = ""
        if container and #args > 2 then
            tech = c4_label(args[3])
        end
        local desc = ""
        if container then
            if #args > 3 then
                desc = c4_label(args[4])
            end
        elseif #args > 2 then
            desc = c4_label(args[3])
        end
        local rows = {}
        for _, text in ipairs({ labelled, tech, desc }) do
            if text ~= "" then
                rows[#rows + 1] = { kind = "text", text = text }
            end
        end
        return { name = alias, label = alias, shape = "", bar = "", rows = rows }
    end

    -- The boundary header a statement opens: the alias and the label its title
    -- carries, or `nil` for a statement that opens no boundary.
    local function c4_boundary_of(statement)
        local trimmed = core.trim(statement)
        if trimmed:sub(-1) ~= "{" then
            return nil
        end
        local call = c4_args_of(core.trim(trimmed:sub(1, #trimmed - 1)))
        if call == nil then
            return nil
        end
        if not core.holds(C4_BOUNDARIES, call.kw) then
            return nil
        end
        local args = call.args
        if #args < 1 then
            return nil
        end
        local alias = c4_label(args[1])
        if alias == "" then
            return nil
        end
        local title = ""
        if #args > 1 then
            title = c4_label(args[2])
        end
        if title == "" then
            title = alias
        end
        return { id = alias, title = title }
    end

    -- The edge a `Rel` statement declares — the plain form, `BiRel` with its arrow
    -- at both ends, and the four directed variants with the side they name. The
    -- five-argument form's tech and description are accepted and ignored. `nil`
    -- answers a statement that declares no relation.
    local function c4_rel_of(statement)
        local call = c4_args_of(statement)
        if call == nil then
            return nil
        end
        local held = nil
        for _, one in ipairs(C4_RELATIONS) do
            if one.kw == call.kw then
                held = one
                break
            end
        end
        if held == nil then
            return nil
        end
        local args = call.args
        if #args < 3 then
            return { bad = true }
        end
        local from = c4_label(args[1])
        local to = c4_label(args[2])
        if from == "" or to == "" then
            return { bad = true }
        end
        return {
            from = from,
            to = to,
            label = c4_label(args[3]),
            from_end = held.from_end,
            to_end = held.to_end,
            from_side = held.from_side,
            to_side = held.to_side,
        }
    end

    -- One list's items, copied: a chain a record holds is never the chain a later
    -- `}` closes.
    local function c4_list_of(list)
        local out = {}
        for index, one in ipairs(list) do
            out[index] = one
        end
        return out
    end

    -- The id one relation end carries at a scope: the node's own id where its scope
    -- is that scope, and the child container's id where the node stands below it.
    local function c4_lifted(name, chain, depth)
        if #chain == depth then
            return name
        end
        return chain[depth + 1]
    end

    -- How deep the scope two chains share reaches: the count of leading boundary
    -- ids they have in common.
    local function c4_shared_depth(one, two)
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

    -- One scope's record: the boxes and containers it holds in declaration order,
    -- the edges it owns, and the records of the scopes nested inside it.
    local function c4_scope_of(key, clusters, boxes, edges)
        local own = {}
        for _, one in ipairs(boxes) do
            if table.concat(one.chain, "/") == key then
                own[#own + 1] = one
            end
        end
        local kids = {}
        for _, one in ipairs(clusters) do
            local head = c4_list_of(one.path)
            head[#head] = nil
            if table.concat(head, "/") == key then
                kids[#kids + 1] = one
            end
        end
        local shown = {}
        for _, one in ipairs(own) do
            shown[#shown + 1] = { order = one.order, node = one.node }
        end
        for _, one in ipairs(kids) do
            shown[#shown + 1] = {
                order = one.order,
                node = { name = one.id, label = one.title, shape = "", bar = "", rows = {} },
            }
        end
        table.sort(shown, function(a, b)
            return a.order < b.order
        end)
        local nodes = {}
        for index, one in ipairs(shown) do
            nodes[index] = one.node
        end
        local below = {}
        for _, one in ipairs(kids) do
            local sub = c4_scope_of(table.concat(one.path, "/"), clusters, boxes, edges)
            below[#below + 1] = {
                id = one.id,
                title = one.title,
                dir = "TB",
                state = false,
                nodes = sub.nodes,
                edges = sub.edges,
                clusters = sub.clusters,
            }
        end
        local mine = {}
        for _, one in ipairs(edges) do
            if table.concat(one.chain, "/") == key then
                mine[#mine + 1] = one.edge
            end
        end
        return { nodes = nodes, edges = mine, clusters = below }
    end

    -- The chain of boundary ids the box or boundary `name` stands in — the root's
    -- own boxes an empty chain, a box inside `b1/b2` the chain `b1 b2`, a boundary
    -- the chain of its parent scope. `nil` answers an id no statement declared.
    local function c4_chain_of(name, boxes, clusters, cluster_ids)
        for _, one in ipairs(boxes) do
            if one.node.name == name then
                return one.chain
            end
        end
        if core.holds(cluster_ids, name) then
            for _, one in ipairs(clusters) do
                if one.id == name then
                    local head = c4_list_of(one.path)
                    head[#head] = nil
                    return head
                end
            end
        end
        return nil
    end

    -- The graph a c4 block declares: its boxes with their rows, the boundaries they
    -- nest in, and the `Rel` edges, each drawn in the deepest scope that holds both
    -- of its ends.
    local function parse_c4(content)
        local statements = parse_mod.statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = core.split_row(header, " ")[1]
        if not core.holds(C4_HEADERS, family) then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local boxes, clusters, relations = {}, {}, {}
        local chain = {}
        local open_line, open_text = 0, ""
        local order = 0
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local boundary, node, rel = nil, nil, nil
            if statement == "}" then
                if #chain == 0 then
                    error(string.format(
                        "  line %d: %s\n  why: no boundary to close",
                        line, statement
                    ), 0)
                end
                chain[#chain] = nil
            elseif statement:sub(1, 6) ~= "title " then
                boundary = c4_boundary_of(statement)
                if boundary == nil then
                    node = c4_node_of(statement)
                end
                if boundary == nil and node == nil then
                    rel = c4_rel_of(statement)
                end
            end
            if boundary ~= nil then
                local path = c4_list_of(chain)
                path[#path + 1] = boundary.id
                clusters[#clusters + 1] = {
                    id = boundary.id,
                    title = boundary.title,
                    path = c4_list_of(path),
                    order = order,
                }
                order = order + 1
                chain = path
                open_line = line
                open_text = statement
            elseif node ~= nil then
                boxes[#boxes + 1] = { chain = c4_list_of(chain), order = order, node = node }
                order = order + 1
            elseif rel ~= nil then
                if rel.bad then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                relations[#relations + 1] = {
                    from = rel.from,
                    to = rel.to,
                    label = rel.label,
                    from_end = rel.from_end,
                    to_end = rel.to_end,
                    from_side = rel.from_side,
                    to_side = rel.to_side,
                    line = line,
                    statement = statement,
                }
            elseif statement ~= "}" and statement:sub(1, 6) ~= "title " then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            end
        end
        if #chain > 0 then
            error(string.format(
                "  line %d: %s\n  why: boundary never closed",
                open_line, open_text
            ), 0)
        end
        local cluster_ids = {}
        for _, one in ipairs(clusters) do
            cluster_ids[#cluster_ids + 1] = one.id
        end
        local edges = {}
        for _, one in ipairs(relations) do
            local from_chain = c4_chain_of(one.from, boxes, clusters, cluster_ids)
            local to_chain = c4_chain_of(one.to, boxes, clusters, cluster_ids)
            if from_chain == nil then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.from
                ), 0)
            end
            if to_chain == nil then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.to
                ), 0)
            end
            if one.from == one.to then
                error(string.format(
                    "  line %d: %s\n  why: the edge connects %s to itself",
                    one.line, one.statement, one.from
                ), 0)
            end
            local shared = c4_shared_depth(from_chain, to_chain)
            local head = {}
            for at = 1, shared do
                head[at] = from_chain[at]
            end
            edges[#edges + 1] = {
                chain = head,
                edge = {
                    from = c4_lifted(one.from, from_chain, shared),
                    to = c4_lifted(one.to, to_chain, shared),
                    label = one.label,
                    dashed = false,
                    thick = false,
                    from_end = one.from_end,
                    to_end = one.to_end,
                    from_side = one.from_side,
                    to_side = one.to_side,
                },
            }
        end
        local root = c4_scope_of("", clusters, boxes, edges)
        if #root.nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared",
                header_line, header
            ), 0)
        end
        return {
            dir = "TB",
            state = false,
            nodes = root.nodes,
            edges = root.edges,
            clusters = root.clusters,
        }
    end

    -- The card for a c4 block: the container cards baked, the layered vertical card
    -- the graph draws, every line held to the width when the drawing stands wider,
    -- and the verbatim source for a block this renderer does not accept.
    local function render_c4(content, width)
        local ok, parsed = pcall(parse_c4, content)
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

    return parse_c4, render_c4
end)()

return {
    parse_c4 = parse_c4,
    render_c4 = render_c4,
}

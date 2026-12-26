-- The block parse: the block family's grid record from its statements.

local core = require("core")
local endpoints = require("endpoints")
local edge_mod = require("edge")
local dialects = require("dialects")
local parse_mod = require("parse")

-- The most column bands a block block may declare. A band holds a box at least
-- three cells wide plus the two-cell gutter, so this many bands already stand
-- wider than any card the renderer draws; a count past it is a typo, not a grid,
-- and rejecting it here keeps the draw from allocating a band per declared
-- column.
local BLOCK_COLUMNS_MAX = 32

-- The span a `:<n>` tail names, one band for a block that names none.
local function block_span_of(raw)
    if raw == nil then
        return 1
    end
    return tonumber(raw)
end

-- The label a block draws: the text its bracket names, or the id itself for a
-- block that names none.
local function block_node_label(id, label)
    local text = dialects.plain_label(label)
    if text == "" then
        return id
    end
    return text
end

-- The declarations one line carries: a block line names its blocks separated
-- by blanks, and a blank inside a bracket, a paren or a brace belongs to the
-- label it stands in, so the split only falls on a blank at the top level.
local function block_decls_of(statement)
    local out = {}
    local held = {}
    local depth = 0
    for _, ch in ipairs(core.clusters(statement)) do
        if ch == "[" or ch == "(" or ch == "{" then
            depth = depth + 1
            held[#held + 1] = ch
        elseif ch == "]" or ch == ")" or ch == "}" then
            if depth > 0 then
                depth = depth - 1
            end
            held[#held + 1] = ch
        elseif (ch == " " or ch == "\t") and depth == 0 then
            if #held > 0 then
                out[#out + 1] = table.concat(held)
                held = {}
            end
        else
            held[#held + 1] = ch
        end
    end
    if #held > 0 then
        out[#out + 1] = table.concat(held)
    end
    return out
end

-- One scope of a block block: its items, its edges and the column count its
-- own `columns` line declares, inherited from the enclosing scope when it
-- declares none. A `block:<id>[:<span>]` opens a composite whose own scope runs
-- to its `end`. Every reject names the statement as written and the physical
-- line it sits on.
local function block_scope_of(entries, at, inherited, family, inner)
    local total = #entries
    local items, edges = {}, {}
    local columns = inherited
    local index = at
    while index <= total do
        local entry = entries[index]
        local statement = entry.statement
        local line = entry.line
        if statement == "end" then
            if not inner then
                error(string.format(
                    "  line %d: %s\n  why: no block to close",
                    line, statement
                ), 0)
            end
            return {
                items = items,
                edges = edges,
                columns = columns,
                next = index + 1,
                closed = true,
            }
        end
        if statement:sub(1, 6) == "block:" then
            local id, span = statement:match("^block:([A-Za-z0-9_.%-]+):([0-9]+)$")
            if id == nil then
                id = statement:match("^block:([A-Za-z0-9_.%-]+)$")
            end
            if id == nil then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            end
            local sub = block_scope_of(entries, index + 1, columns, family, true)
            if not sub.closed then
                error(string.format(
                    "  line %d: %s\n  why: block never closed",
                    line, statement
                ), 0)
            end
            items[#items + 1] = {
                kind = "composite",
                id = id,
                title = id,
                span = block_span_of(span),
                line = line,
                statement = statement,
                columns = sub.columns,
                items = sub.items,
                edges = sub.edges,
            }
            index = sub.next
        elseif statement:sub(1, 8) == "columns " then
            local word = core.trim(statement:match("^columns%s+(.+)$") or "")
            if word == "auto" then
                error(string.format(
                    "  line %d: %s\n  why: the auto balance is not supported",
                    line, statement
                ), 0)
            end
            local count = nil
            if word:match("^[+-]?%d+$") then
                count = tonumber(word)
            end
            if count == nil or count < 1 then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            end
            if count > BLOCK_COLUMNS_MAX then
                error(string.format(
                    "  line %d: %s\n  why: the columns count is too large",
                    line, statement
                ), 0)
            end
            columns = count
            index = index + 1
        elseif columns == nil then
            error(string.format(
                "  line %d: %s\n  why: columns is not declared",
                line, statement
            ), 0)
        elseif statement:sub(1, 6) == "style " or statement:sub(1, 10) == "classDef " then
            index = index + 1
        else
            local read = edge_mod.flow_edges_of(statement, false)
            if read ~= nil then
                for _, pair in ipairs(read) do
                    edges[#edges + 1] = {
                        from = pair.from,
                        to = pair.to,
                        label = pair.label,
                        from_end = pair.from_end or "none",
                        to_end = pair.to_end or "arrow",
                        line = line,
                        statement = statement,
                    }
                end
            else
                for _, decl in ipairs(block_decls_of(statement)) do
                    local head, digits = decl:match("^(.-):([0-9]+)$")
                    local text, span = nil, 1
                    if head ~= nil and head ~= "" then
                        text = core.trim(head)
                        span = tonumber(digits)
                    else
                        text = core.trim(decl)
                    end
                    if text == "space" then
                        items[#items + 1] = {
                            kind = "space",
                            span = span,
                            line = line,
                            statement = statement,
                        }
                    else
                        local node = endpoints.flow_endpoint_of(text)
                        if node == nil then
                            error(string.format(
                                "  line %d: %s\n  why: not a recognizable %s statement",
                                line, statement, family
                            ), 0)
                        end
                        if span > columns then
                            error(string.format(
                                "  line %d: %s\n  why: the span is wider than the columns",
                                line, statement
                            ), 0)
                        end
                        items[#items + 1] = {
                            kind = "block",
                            id = node.id,
                            label = block_node_label(node.id, node.label),
                            shape = node.shape,
                            span = span,
                            line = line,
                            statement = statement,
                        }
                    end
                end
            end
            index = index + 1
        end
    end
    return { items = items, edges = edges, columns = columns, next = index, closed = false }
end

-- The items of one scope placed on the grid: each takes the next free band of
-- its row and wraps to the next row when its span does not fit the bands that
-- remain. A composite's own items are placed by the columns its scope declares.
local function block_place(items, columns)
    local out = {}
    local row = 0
    local col = 0
    for _, item in ipairs(items) do
        local span = item.span
        if span > columns then
            error(string.format(
                "  line %d: %s\n  why: the span is wider than the columns",
                item.line, item.statement
            ), 0)
        end
        if col + span > columns then
            row = row + 1
            col = 0
        end
        local placed = core.copy_of(item)
        placed.row = row
        placed.col = col
        if placed.kind == "composite" then
            placed.items = block_place(placed.items, placed.columns)
        end
        out[#out + 1] = placed
        col = col + span
    end
    return out
end

-- The placed box an id names in one scope, or `nil` for an id the scope does
-- not draw as a box.
local function block_box_of(items, id)
    for _, one in ipairs(items) do
        if one.kind == "block" and one.id == id then
            return one
        end
    end
    return nil
end

-- The connectors of one scope checked: each links two boxes of the scope, and
-- one that names a box the scope does not draw throws. A box connected to
-- itself has no run this renderer draws, so it throws too.
local function block_verify(items, edges)
    for _, edge in ipairs(edges) do
        if edge.from == edge.to then
            error(string.format(
                "  line %d: %s\n  why: a box cannot connect to itself",
                edge.line, edge.statement
            ), 0)
        end
        if block_box_of(items, edge.from) == nil then
            error(string.format(
                "  line %d: %s\n  why: no block named %s",
                edge.line, edge.statement, edge.from
            ), 0)
        end
        if block_box_of(items, edge.to) == nil then
            error(string.format(
                "  line %d: %s\n  why: no block named %s",
                edge.line, edge.statement, edge.to
            ), 0)
        end
    end
    for _, item in ipairs(items) do
        if item.kind == "composite" then
            block_verify(item.items, item.edges)
        end
    end
end

-- The grid record a block block declares: its columns, its placed items —
-- every composite carrying its own placed items — and its connectors, checked
-- against the boxes the scope draws.
local function parse_block(content)
    local statements = parse_mod.statements_of(content)
    if #statements == 0 then
        error("  line 1\n  why: empty source", 0)
    end
    local header = statements[1].statement
    local header_line = statements[1].line
    local words = core.split_row((header:gsub("%s+", " ")), " ")
    local family = words[1]
    if family ~= "block" and family ~= "block-beta" then
        error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
    end
    if #words > 1 then
        error(string.format(
            "  line %d: %s\n  why: not a recognizable %s statement",
            header_line, header, family
        ), 0)
    end
    local body = {}
    for index = 2, #statements do
        body[#body + 1] = statements[index]
    end
    local scope = block_scope_of(body, 1, nil, family, false)
    if scope.columns == nil then
        error(string.format(
            "  line %d: %s\n  why: columns is not declared",
            header_line, header
        ), 0)
    end
    local items = block_place(scope.items, scope.columns)
    block_verify(items, scope.edges)
    return { family = family, columns = scope.columns, items = items, edges = scope.edges }
end

return {
    parse_block = parse_block,
}

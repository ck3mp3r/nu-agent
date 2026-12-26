-- The class parse: the class statement readers and the parse entry point.

local core = require("core")
local dialects = require("dialects")
local parse_mod = require("parse")
local class_draw = require("class.draw")

-- The relation separators, each with the ends and the line style it names.
-- The two diamond forms carry their glyph at both ends. The longer tokens
-- stand first so a run that starts one of them reads as that form.
local CLASS_SEPARATORS = {
    { token = "<|--", from = "triangle-open", to = "none", dashed = false },
    { token = "--|>", from = "none", to = "triangle-open", dashed = false },
    { token = "*--", from = "diamond-fill", to = "diamond-fill", dashed = false },
    { token = "--*", from = "diamond-fill", to = "diamond-fill", dashed = false },
    { token = "o--", from = "diamond-open", to = "diamond-open", dashed = false },
    { token = "--o", from = "diamond-open", to = "diamond-open", dashed = false },
    { token = "<..", from = "arrow", to = "none", dashed = true },
    { token = "..>", from = "none", to = "arrow", dashed = true },
    { token = "<--", from = "arrow", to = "none", dashed = false },
    { token = "-->", from = "none", to = "arrow", dashed = false },
    { token = "..", from = "none", to = "none", dashed = true },
    { token = "--", from = "none", to = "none", dashed = false },
}

-- Where a class box stands in the node list, or `nil` for one no statement
-- declared.
local function class_index_of(nodes, id)
    for index, one in ipairs(nodes) do
        if one.name == id then
            return index
        end
    end
    return nil
end

-- The node list with a class box declared: a new box carries the label its
-- bracket names, or its id when it names none, and the namespace scope it
-- stands in; a box already standing takes a label a later declaration gives it
-- and keeps its rows.
local function class_declare(nodes, id, label, scope)
    local at = class_index_of(nodes, id)
    if at == nil then
        local shown = label
        if shown == "" then
            shown = id
        end
        nodes[#nodes + 1] = {
            name = id,
            label = shown,
            shape = "",
            bar = "",
            rows = {},
            scope = scope,
        }
        return nodes
    end
    if label == "" then
        return nodes
    end
    nodes[at].label = label
    return nodes
end

-- The node list with one member row appended to a class box, the box declared
-- first when no statement named it yet.
local function class_add_row(nodes, id, text, scope)
    class_declare(nodes, id, "", scope)
    local at = class_index_of(nodes, id)
    local rows = nodes[at].rows
    rows[#rows + 1] = { kind = "text", text = text }
    return nodes
end

-- The namespace a statement opens: its id, or `nil` for a statement that opens
-- none.
local function class_namespace_of(statement)
    return statement:match("^namespace%s+([A-Za-z0-9_.%-]+)%s*{$")
end

-- The class box a statement declares: its id, the label its bracket names, and
-- whether the statement opens a body the following lines fill.
local function class_box_of(statement)
    local id, rest = statement:match("^class%s+([A-Za-z0-9_.%-~]+)(.*)$")
    if id == nil then
        return nil
    end
    local label = ""
    if rest:sub(1, 1) == "[" then
        local held = rest:match("^%[([^%]]*)%]")
        if held == nil then
            return nil
        end
        label = held
        rest = rest:sub(#held + 3)
    end
    local open = false
    if rest:match("^%s*{$") then
        open = true
    elseif not rest:match("^%s*$") then
        return nil
    end
    return { id = id, label = dialects.plain_label(label), open = open }
end

-- One `Foo : member` line: the class it appends to and the row text as
-- written.
local function class_member_of(statement)
    local id, text = statement:match("^([A-Za-z0-9_.%-~]+)%s*:%s*(.+)$")
    if id == nil then
        return nil
    end
    local written = core.trim(text)
    if written == "" then
        return nil
    end
    return { id = id, text = written }
end

-- A note: `note for <id> "text"` attaches to a class box, and a floating
-- `note "text"` names no box, so the notes split hands it to the card's foot.
local function class_note_of(statement)
    local id, text = statement:match('^note%s+for%s+([A-Za-z0-9_.%-]+)%s+"([^"]*)"$')
    if id ~= nil then
        local shown = core.trim(text)
        if shown ~= "" then
            return { state = id, text = shown }
        end
    end
    local free = statement:match('^note%s+"([^"]*)"$')
    if free ~= nil then
        local shown = core.trim(free)
        if shown ~= "" then
            return { state = "", text = shown }
        end
    end
    return nil
end

-- One side of a relation: the class it names and the cardinality string written
-- beside it, before the id or after it.
local function class_side_of(text)
    local rest = core.trim(text)
    local before = nil
    if rest:sub(1, 1) == '"' then
        local held = rest:match('^"([^"]*)"')
        if held == nil then
            return nil
        end
        local after_quote = rest:sub(#held + 3)
        rest = after_quote:match("^%s+(.*)$")
        if rest == nil then
            return nil
        end
        before = held
    end
    local id, tail = rest:match("^([A-Za-z0-9_.%-~]+)(.*)$")
    if id == nil then
        return nil
    end
    local after = nil
    if tail ~= "" then
        after = tail:match('^%s+"([^"]*)"$')
        if after == nil then
            return nil
        end
    end
    local card = ""
    if before ~= nil then
        card = before
    elseif after ~= nil then
        card = after
    end
    return { id = id, card = card }
end

-- The separator one relation head carries: the leftmost token of the table
-- that still leaves a right-hand side to read, and where it stands.
local function class_separator_of(text)
    for at = 1, #text do
        for _, one in ipairs(CLASS_SEPARATORS) do
            if text:sub(at, at + #one.token - 1) == one.token then
                local tail = text:sub(at + #one.token)
                if tail:match("^%s*%S") then
                    return one, at
                end
            end
        end
    end
    return nil, 0
end

-- The edge a relation statement declares: its two boxes, the ends and the line
-- style its separator names, and the label its cardinalities fold into — the
-- two strings joined by `·`, with a written label appended after the fold.
-- `nil` answers a statement that is no relation.
local function class_relation_of(statement)
    local head, written = statement:match("^(.-)%s*:%s*(.+)$")
    if head == nil or head == "" then
        head = statement
        written = ""
    else
        written = core.trim(written)
    end
    local sep, at = class_separator_of(head)
    if sep == nil then
        return nil
    end
    local left = class_side_of(head:sub(1, at - 1))
    local right = class_side_of(head:sub(at + #sep.token))
    if left == nil or right == nil then
        return nil
    end
    local cards = {}
    if left.card ~= "" then
        cards[#cards + 1] = left.card
    end
    if right.card ~= "" then
        cards[#cards + 1] = right.card
    end
    local fold = table.concat(cards, " · ")
    local label = written
    if fold ~= "" then
        if written == "" then
            label = fold
        else
            label = fold .. " " .. written
        end
    end
    return {
        from = left.id,
        to = right.id,
        label = label,
        dashed = sep.dashed,
        from_end = sep.from,
        to_end = sep.to,
    }
end

-- The statement kind one line of a class block declares: the reader its kind
-- names and the record that reader answered, or `nil` for a line the vocabulary
-- does not name. The readers are tried in the order the vocabulary lists them,
-- so a `Foo : member` line never reads as a relation and a `note for Foo "x"`
-- line never reads as a class box.
local function class_read_of(statement)
    local note = class_note_of(statement)
    if note ~= nil then
        return { kind = "note", note = note }
    end
    local space = class_namespace_of(statement)
    if space ~= nil then
        return { kind = "namespace", id = space }
    end
    local box = class_box_of(statement)
    if box ~= nil then
        return { kind = "box", box = box }
    end
    local member = class_member_of(statement)
    if member ~= nil then
        return { kind = "member", member = member }
    end
    local relation = class_relation_of(statement)
    if relation ~= nil then
        return { kind = "relation", relation = relation }
    end
    return nil
end

-- The graph a class block declares: its class boxes with the rows their bodies
-- and member lines gave them — nested in the namespace containers the block drew
-- — its relations, and the notes it carries. Every reject names the statement
-- as written, its physical line, and the family the header declared.
local function parse_class(content)
    local statements = parse_mod.statements_of(content)
    if #statements == 0 then
        error("  line 1\n  why: empty source", 0)
    end
    local header = statements[1].statement
    local header_line = statements[1].line
    local family = core.split_row(header, " ")[1]
    if family ~= "classDiagram" and family ~= "classDiagram-v2" then
        error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
    end
    local nodes, edges, notes, spaces, frames = {}, {}, {}, {}, {}
    for index = 2, #statements do
        local statement = statements[index].statement
        local line = statements[index].line
        local top = frames[#frames]
        if top ~= nil and top.kind == "class" then
            if statement == "}" then
                frames[#frames] = nil
            else
                class_add_row(nodes, top.id, statement, class_draw.class_scope_key(frames))
            end
        elseif statement == "}" then
            if #frames == 0 then
                error(string.format(
                    "  line %d: %s\n  why: no class body to close",
                    line, statement
                ), 0)
            end
            frames[#frames] = nil
        elseif statement:sub(1, 10) ~= "direction " then
            local read = class_read_of(statement)
            if read == nil then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            elseif read.kind == "note" then
                notes[#notes + 1] = read.note
            elseif read.kind == "namespace" then
                local path = {}
                local key = class_draw.class_scope_key(frames)
                if key ~= "" then
                    for _, one in ipairs(core.split_row(key, "/")) do
                        if one ~= "" then
                            path[#path + 1] = one
                        end
                    end
                end
                path[#path + 1] = read.id
                spaces[#spaces + 1] = {
                    id = read.id,
                    title = read.id,
                    path = path,
                    line = line,
                    statement = statement,
                }
                frames[#frames + 1] = {
                    kind = "namespace",
                    id = read.id,
                    line = line,
                    statement = statement,
                }
            elseif read.kind == "box" then
                class_declare(nodes, read.box.id, read.box.label, class_draw.class_scope_key(frames))
                if read.box.open then
                    frames[#frames + 1] = {
                        kind = "class",
                        id = read.box.id,
                        line = line,
                        statement = statement,
                    }
                end
            elseif read.kind == "member" then
                class_add_row(nodes, read.member.id, read.member.text, class_draw.class_scope_key(frames))
            else
                local relation = read.relation
                if relation.from == relation.to then
                    error(string.format(
                        "  line %d: %s\n  why: the edge connects %s to itself",
                        line, statement, relation.from
                    ), 0)
                end
                class_declare(nodes, relation.from, "", class_draw.class_scope_key(frames))
                class_declare(nodes, relation.to, "", class_draw.class_scope_key(frames))
                edges[#edges + 1] = {
                    from = relation.from,
                    to = relation.to,
                    label = relation.label,
                    dashed = relation.dashed,
                    thick = false,
                    from_end = relation.from_end,
                    to_end = relation.to_end,
                }
            end
        end
    end
    if #frames > 0 then
        local left = frames[#frames]
        local why = "class body never closed"
        if left.kind == "namespace" then
            why = "namespace never closed"
        end
        error(string.format(
            "  line %d: %s\n  why: %s",
            left.line, left.statement, why
        ), 0)
    end
    local scoped = {}
    for _, one in ipairs(edges) do
        local from_chain = class_draw.class_chain_of(one.from, nodes)
        local to_chain = class_draw.class_chain_of(one.to, nodes)
        local shared = class_draw.class_shared_depth(from_chain, to_chain)
        local chain = {}
        for index = 1, shared do
            chain[index] = from_chain[index]
        end
        local edge = core.copy_of(one)
        edge.from = class_draw.class_lifted(one.from, from_chain, shared)
        edge.to = class_draw.class_lifted(one.to, to_chain, shared)
        scoped[#scoped + 1] = { chain = chain, edge = edge }
    end
    -- A note stands in the namespace of the class it annotates, so a note for a
    -- class inside a namespace draws under its box inside the walls; a floating
    -- note names no box and stays at the card's foot.
    local scoped_notes = {}
    for _, one in ipairs(notes) do
        local chain = {}
        if one.state ~= "" then
            chain = class_draw.class_chain_of(one.state, nodes)
        end
        scoped_notes[#scoped_notes + 1] = { chain = chain, note = one }
    end
    local root = class_draw.class_scope_of("", spaces, nodes, scoped, scoped_notes)
    local graph = {
        dir = "TB",
        state = false,
        nodes = root.nodes,
        edges = root.edges,
        clusters = root.clusters,
    }
    if root.notes ~= nil and #root.notes > 0 then
        graph.notes = root.notes
    end
    return graph
end

return {
    parse_class = parse_class,
}

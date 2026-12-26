-- The er family: the er parse and its card.

local core = require("core")
local parse_mod = require("parse")
local rows_tb = require("rows-tb")
local ladder = require("ladder")

local parse_er, render_er = (function()
    -- The relation ends, each with the composed kind it draws: a two-cell pair
    -- whose head stands at the box wall and whose tail stands one cell back along
    -- the run.
    local ER_ENDS = {
        { token = "||", kind = "bar-bar" },
        { token = "|o", kind = "bar-circle" },
        { token = "o|", kind = "bar-circle" },
        { token = "}o", kind = "foot-circle" },
        { token = "o{", kind = "foot-circle" },
        { token = "}|", kind = "foot-bar" },
        { token = "|{", kind = "foot-bar" },
    }

    -- The kind one end token draws, or `nil` for a token outside the table.
    local function er_end_kind(token)
        for _, one in ipairs(ER_ENDS) do
            if one.token == token then
                return one.kind
            end
        end
        return nil
    end

    -- Where an entity box stands in the node list, or `nil` for one no statement
    -- named.
    local function er_index_of(nodes, id)
        for index, one in ipairs(nodes) do
            if one.name == id then
                return index
            end
        end
        return nil
    end

    -- The node list with an entity box declared, its box carrying no rows until an
    -- attribute block or a mention gives it some.
    local function er_declare(nodes, id)
        if er_index_of(nodes, id) ~= nil then
            return nodes
        end
        nodes[#nodes + 1] = { name = id, label = id, shape = "", bar = "", rows = {} }
        return nodes
    end

    -- The node list with one attribute row appended to an entity box.
    local function er_add_row(nodes, id, text)
        er_declare(nodes, id)
        local rows = nodes[er_index_of(nodes, id)].rows
        rows[#rows + 1] = { kind = "text", text = text }
        return nodes
    end

    -- The tokens a statement carries: a run of blanks separates two of them.
    local function er_words(statement)
        local count = 0
        for _ in statement:gmatch("%S+") do
            count = count + 1
        end
        return count
    end

    -- The edge a relation statement declares: its two entities, the end kinds
    -- either side of its separator, whether the separator is dotted, and the label
    -- it trails. `nil` answers a statement that is no relation.
    local function er_relation_of(statement)
        local a, rest = statement:match("^([A-Za-z0-9_.%-]+)%s+(.+)$")
        if a == nil then
            return nil
        end
        local from_end = er_end_kind(rest:sub(1, 2))
        if from_end == nil then
            return nil
        end
        rest = rest:sub(3):match("^%s*(.*)$")
        local sep = rest:sub(1, 2)
        if sep ~= "--" and sep ~= ".." then
            return nil
        end
        rest = rest:sub(3):match("^%s*(.*)$")
        local to_end = er_end_kind(rest:sub(1, 2))
        if to_end == nil then
            return nil
        end
        rest = rest:sub(3)
        local space, tail = rest:match("^(%s+)(.*)$")
        if space == nil then
            return nil
        end
        local b, label = tail:match("^([A-Za-z0-9_.%-]+)%s*:%s*(.+)$")
        if b == nil then
            b = tail:match("^([A-Za-z0-9_.%-]+)$")
            label = ""
        end
        if b == nil then
            return nil
        end
        return {
            from = a,
            to = b,
            label = core.trim(label),
            dashed = sep == "..",
            from_end = from_end,
            to_end = to_end,
        }
    end

    -- The graph an er block declares: its entity boxes with one row per attribute
    -- written, its relations, and nothing else. Every reject names the statement as
    -- written, its physical line, and the family the header named.
    local function parse_er(content)
        local statements = parse_mod.statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = core.split_row(header, " ")[1]
        if family ~= "erDiagram" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local nodes, edges = {}, {}
        local open = ""
        local open_line, open_text = 0, ""
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            if open ~= "" then
                if statement == "}" then
                    open = ""
                elseif er_words(statement) < 2 then
                    error(string.format(
                        "  line %d: %s\n  why: an attribute names a type and a name",
                        line, statement
                    ), 0)
                else
                    er_add_row(nodes, open, statement)
                end
            elseif statement == "}" then
                error(string.format(
                    "  line %d: %s\n  why: no entity block to close",
                    line, statement
                ), 0)
            else
                local id = statement:match("^([A-Za-z0-9_.%-]+)%s*{$")
                if id ~= nil then
                    er_declare(nodes, id)
                    open = id
                    open_line = line
                    open_text = statement
                else
                    local relation = er_relation_of(statement)
                    if relation ~= nil then
                        if relation.from == relation.to then
                            error(string.format(
                                "  line %d: %s\n  why: the edge connects %s to itself",
                                line, statement, relation.from
                            ), 0)
                        end
                        er_declare(nodes, relation.from)
                        er_declare(nodes, relation.to)
                        edges[#edges + 1] = {
                            from = relation.from,
                            to = relation.to,
                            label = relation.label,
                            dashed = relation.dashed,
                            thick = false,
                            from_end = relation.from_end,
                            to_end = relation.to_end,
                        }
                    elseif er_words(statement) == 1 then
                        er_declare(nodes, statement)
                    else
                        error(string.format(
                            "  line %d: %s\n  why: not a recognizable %s statement",
                            line, statement, family
                        ), 0)
                    end
                end
            end
        end
        if open ~= "" then
            error(string.format(
                "  line %d: %s\n  why: entity block never closed",
                open_line, open_text
            ), 0)
        end
        if #nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared",
                header_line, header
            ), 0)
        end
        return { dir = "TB", state = false, nodes = nodes, edges = edges }
    end

    -- The card for an er block: the layered vertical card the graph draws at a
    -- channel depth of four — the rows a two-cell end at either side of one relation
    -- fills — every line held to the width when the drawing stands wider, and the
    -- verbatim source for a block this renderer does not accept.
    local function render_er(content, width)
        local ok, parsed = pcall(parse_er, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local rows = rows_tb.flow_rows_tb(parsed, false, 4)
        local out = {}
        for index, row in ipairs(rows) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_er, render_er
end)()

return {
    parse_er = parse_er,
    render_er = render_er,
}

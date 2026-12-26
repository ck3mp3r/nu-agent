-- The requirement family: the requirement parse and its card.

local core = require("core")
local parse_mod = require("parse")
local rows_tb = require("rows-tb")
local ladder = require("ladder")

local parse_requirement, render_requirement = (function()
    -- The box kinds the family draws, each the title its box carries.
    local REQUIREMENT_KINDS = {
        "requirement",
        "functionalRequirement",
        "interfaceRequirement",
        "performanceRequirement",
        "physicalRequirement",
        "designConstraint",
        "element",
    }

    -- The relation verbs a statement may name between its two ids.
    local REQUIREMENT_RELATIONS = {
        "contains",
        "copies",
        "derives",
        "refines",
        "satisfies",
        "traces",
        "verifies",
    }

    -- The node list with one field row appended to a box, the row drawn as written.
    local function requirement_add_row(nodes, id, text)
        for _, one in ipairs(nodes) do
            if one.name == id then
                one.rows[#one.rows + 1] = { kind = "text", text = text }
                return nodes
            end
        end
        return nodes
    end

    -- The graph a requirement block declares: its boxes — each titled with the kind
    -- it was declared as and carrying its name as the first row, then one row per
    -- field line as written — and its relations, which connect declared ids only.
    local function parse_requirement(content)
        local statements = parse_mod.statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = core.split_row(header, " ")[1]
        if family ~= "requirementDiagram" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local nodes, relations = {}, {}
        local open = ""
        local open_line, open_text = 0, ""
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            if open ~= "" then
                if statement == "}" then
                    open = ""
                else
                    requirement_add_row(nodes, open, statement)
                end
            elseif statement == "}" then
                error(string.format(
                    "  line %d: %s\n  why: no box to close",
                    line, statement
                ), 0)
            else
                local kind, name = statement:match("^([A-Za-z]+)%s+([A-Za-z0-9_.%-]+)%s*{$")
                if kind ~= nil and core.holds(REQUIREMENT_KINDS, kind) then
                    nodes[#nodes + 1] = {
                        name = name,
                        label = kind,
                        shape = "",
                        bar = "",
                        rows = { { kind = "text", text = name } },
                    }
                    open = name
                    open_line = line
                    open_text = statement
                elseif kind ~= nil then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                else
                    local a, verb, b = statement:match(
                        "^([A-Za-z0-9_.%-]+)%s*%-%s*([A-Za-z]+)%s*%-%s*>%s*([A-Za-z0-9_.%-]+)$"
                    )
                    if a ~= nil and core.holds(REQUIREMENT_RELATIONS, verb) then
                        relations[#relations + 1] = {
                            from = a,
                            to = b,
                            line = line,
                            statement = statement,
                        }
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
                "  line %d: %s\n  why: box never closed",
                open_line, open_text
            ), 0)
        end
        if #nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared",
                header_line, header
            ), 0)
        end
        local ids = {}
        for _, one in ipairs(nodes) do
            ids[#ids + 1] = one.name
        end
        local edges = {}
        for _, one in ipairs(relations) do
            if not core.holds(ids, one.from) then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.from
                ), 0)
            end
            if not core.holds(ids, one.to) then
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
            edges[#edges + 1] = {
                from = one.from,
                to = one.to,
                label = "",
                dashed = false,
                thick = false,
                from_end = "none",
                to_end = "arrow",
            }
        end
        return { dir = "TB", state = false, nodes = nodes, edges = edges }
    end

    -- The card for a requirement block: the layered vertical card the graph draws,
    -- every line held to the width when the drawing stands wider, and the verbatim
    -- source for a block this renderer does not accept.
    local function render_requirement(content, width)
        local ok, parsed = pcall(parse_requirement, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local rows = rows_tb.flow_rows_tb(parsed, false)
        local out = {}
        for index, row in ipairs(rows) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_requirement, render_requirement
end)()

return {
    parse_requirement = parse_requirement,
    render_requirement = render_requirement,
}

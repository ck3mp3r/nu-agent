-- Dialect statements: the usecase, architecture and agentflow rewrites into
-- the flowchart statements the engine reads.

local core = require("core")

-- The label a dialect declaration names, as the card shows it: trimmed, and the
-- quotes a quoted label wraps stripped, which is the rule a container title
-- reads by. A block reads its own labels by the same rule.
local plain_label

-- The three dialect translators the flowchart parse calls: each rewrites a
-- dialect's statements into the flowchart statements the engine already reads,
-- every rewritten statement keeping the physical line it was written on.
local usecase_of
local agentflow_of
local architecture_of

do
    plain_label = function(text)
        local written = core.trim(text)
        if #written > 1 and written:sub(1, 1) == '"' and written:sub(-1) == '"' then
            return written:sub(2, -2)
        end
        return written
    end

    -- The container a `systemBoundary` header opens: the `subgraph` header the
    -- tree reader pairs with `end`, carrying the id and the title as written.
    -- `nil` answers a statement that opens no boundary, a malformed one included
    -- — it passes through and the flow grammar rejects it under the family.
    local function usecase_boundary_of(statement)
        local id, title = statement:match("^systemBoundary%s+([A-Za-z0-9_.%-]+)(%s*%[[^%]]*%])$")
        if id == nil then
            id = statement:match("^systemBoundary%s+([A-Za-z0-9_.%-]+)$")
            title = ""
        end
        if id == nil then
            return nil
        end
        return "subgraph " .. id .. title
    end

    -- The node an `actor` declaration names: the square box the flow grammar draws
    -- for an id, labelled with the text behind `as` when the declaration carries
    -- one. The text is quoted or bare, the quotes stripped the way a container
    -- title's are, and a declaration whose text is empty answers `nil` so it
    -- passes through unread.
    local function usecase_actor_of(statement)
        local id, raw = statement:match("^actor%s+([A-Za-z0-9_.%-]+)%s+as%s+(.+)$")
        if id == nil then
            return statement:match("^actor%s+([A-Za-z0-9_.%-]+)$")
        end
        local text = plain_label(raw)
        if text == "" then
            return nil
        end
        return id .. "[" .. text .. "]"
    end

    -- The statements a usecase block reads, translated into the flowchart
    -- statements the engine draws. A `systemBoundary` opens a scope `end` closes,
    -- and a boundary the block leaves open throws, naming the header the block
    -- wrote and its line — the tree reader would otherwise name the `subgraph`
    -- this translation made of it.
    usecase_of = function(entries)
        local out = {}
        local open = {}
        for _, entry in ipairs(entries) do
            local statement = entry.statement
            local line = entry.line
            local boundary = usecase_boundary_of(statement)
            if boundary ~= nil then
                open[#open + 1] = entry
                out[#out + 1] = { line = line, statement = boundary }
            elseif statement == "end" and #open > 0 then
                open[#open] = nil
                out[#out + 1] = entry
            else
                local actor = usecase_actor_of(statement)
                if actor ~= nil then
                    out[#out + 1] = { line = line, statement = actor }
                else
                    out[#out + 1] = entry
                end
            end
        end
        if #open > 0 then
            local opener = open[#open]
            error(string.format(
                "  line %d: %s\n  why: systemBoundary never closed",
                opener.line, opener.statement
            ), 0)
        end
        return out
    end

    -- The engine shape each agentflow alias draws: the round, subroutine, leaning,
    -- curly, stadium and hexagon bracket forms the endpoint reader already draws.
    -- A `lin-doc` has no engine glyph, so `refdoc` takes the closest box the engine
    -- has.
    local AGENTFLOW_SHAPES = {
        task = { "(", ")" },
        tool = { "[[", "]]" },
        input = { "[/", "/]" },
        decision = { "{", "}" },
        refdoc = { "([", "])" },
        action = { "{{", "}}" },
    }

    -- The `subgraph` header a `flow` declaration opens: its id and the title its
    -- bracket names, the quotes stripped the way the tree reader strips them.
    -- `nil` answers a statement that opens no flow.
    local function agentflow_flow_of(statement)
        local id, title = statement:match("^flow%s+([A-Za-z0-9_.%-]+)%s*%[([^%]]*)%]$")
        if id == nil then
            id = statement:match("^flow%s+([A-Za-z0-9_.%-]+)$")
            title = ""
        end
        if id == nil then
            return nil
        end
        local shown = plain_label(title)
        if shown == "" then
            return "subgraph " .. id
        end
        return "subgraph " .. id .. "[" .. shown .. "]"
    end

    -- The engine node a statement carrying an `@{ shape: <alias> }` tail declares.
    -- `nil` answers a statement with no tail, which passes through unread. A tail
    -- the shape grammar does not name, a declaration the tail hangs off that names
    -- no node, and an alias outside the table all throw, naming the statement as
    -- written and its line.
    local function agentflow_node_of(statement, line, family)
        if not statement:find("@{", 1, true) then
            return nil
        end
        local head, alias = statement:match("^(.-)@{%s*shape:%s*([A-Za-z0-9%-]+)%s*%}$")
        local id, label = nil, ""
        if head ~= nil then
            local decl = core.trim(head)
            id, label = decl:match("^([A-Za-z0-9_.%-]+)%[([^%]]*)%]$")
            if id == nil then
                id = decl:match("^([A-Za-z0-9_.%-]+)$")
                label = ""
            end
        end
        if id == nil then
            error(string.format(
                "  line %d: %s\n  why: not a recognizable %s statement",
                line, statement, family
            ), 0)
        end
        local shape = AGENTFLOW_SHAPES[alias]
        if shape == nil then
            error(string.format(
                "  line %d: %s\n  why: unknown agentflow shape",
                line, statement
            ), 0)
        end
        local text = plain_label(label)
        if text == "" then
            text = id
        end
        return id .. shape[1] .. text .. shape[2]
    end

    -- The flowchart statements an agentflow block reads: every `flow` header its
    -- `subgraph`, every `@{ shape: ... }` node its engine bracket, and every other
    -- statement as the block wrote it. A `flow` the block leaves open throws,
    -- naming the header the block wrote and its line — the tree reader would
    -- otherwise name the `subgraph` this translation made of it.
    agentflow_of = function(entries, family)
        local out = {}
        local open = {}
        for _, entry in ipairs(entries) do
            local statement = entry.statement
            local line = entry.line
            local flow = agentflow_flow_of(statement)
            if flow ~= nil then
                open[#open + 1] = entry
                out[#out + 1] = { line = line, statement = flow }
            elseif statement == "end" and #open > 0 then
                open[#open] = nil
                out[#out + 1] = entry
            else
                local node = agentflow_node_of(statement, line, family)
                if node ~= nil then
                    out[#out + 1] = { line = line, statement = node }
                else
                    out[#out + 1] = entry
                end
            end
        end
        if #open > 0 then
            local opener = open[#open]
            error(string.format(
                "  line %d: %s\n  why: flow never closed",
                opener.line, opener.statement
            ), 0)
        end
        return out
    end

    -- One architecture declaration: the id, the label its bracket names and the
    -- group its `in` names, or `nil` for a statement that declares none. The icon
    -- between the id and the label drops; a malformed declaration answers `nil`.
    local function architecture_decl_of(statement, keyword)
        local id, rest = statement:match("^" .. keyword .. "%s+([A-Za-z0-9_.%-]+)(.*)$")
        if id == nil then
            return nil
        end
        local icon = rest:match("^%(%([^%)]*%)%)")
        if icon == nil then
            icon = rest:match("^%([^%)]*%)")
        end
        if icon ~= nil then
            rest = rest:sub(#icon + 1)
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
        local group = ""
        if rest ~= "" then
            group = rest:match("^%s+in%s+([A-Za-z0-9_.%-]+)$") or ""
            if group == "" then
                return nil
            end
        end
        return { id = id, label = plain_label(label), group = group }
    end

    -- The container a `group` declaration opens: its id, the label its bracket
    -- names, the group it sits in, and the statement as written.
    local function architecture_group_of(statement, line)
        local decl = architecture_decl_of(statement, "group")
        if decl == nil then
            return nil
        end
        return {
            id = decl.id,
            label = decl.label,
            parent = decl.group,
            line = line,
            raw = statement,
        }
    end

    -- The node a `service` or `junction` declaration names: the id, the statement
    -- that draws it — the labelled square box a service carries, the bare box of a
    -- junction — and the group its `in` puts it in. `nil` answers a statement that
    -- declares neither.
    local function architecture_member_of(statement, line)
        local service = architecture_decl_of(statement, "service")
        if service ~= nil then
            local node = service.id
            if service.label ~= "" then
                node = service.id .. "[" .. service.label .. "]"
            end
            return {
                id = service.id,
                node = node,
                group = service.group,
                line = line,
                raw = statement,
            }
        end
        local id, group = statement:match("^junction%s+([A-Za-z0-9_.%-]+)%s+in%s+([A-Za-z0-9_.%-]+)$")
        if id == nil then
            id = statement:match("^junction%s+([A-Za-z0-9_.%-]+)$")
            group = ""
        end
        if id == nil then
            return nil
        end
        return { id = id, node = id, group = group, line = line, raw = statement }
    end

    -- The flowchart edge an architecture edge names: the two ids and the
    -- arrowheads the statement carries between its side letters. A bare `--` draws
    -- the flow's `---`, each arrow its own headed form, and a label mid-arrow the
    -- flowchart's `-- text -->` form. `nil` answers an arrow pair this renderer
    -- does not draw.
    local function architecture_edge_text(a, b, mid)
        if mid == "--" then
            return a .. " --- " .. b
        end
        if mid == "-->" then
            return a .. " --> " .. b
        end
        if mid == "<--" then
            return a .. " <-- " .. b
        end
        if mid == "<-->" then
            return a .. " <--> " .. b
        end
        local held = mid:match("^%-%-%s+([^%-]+)%s+%-%->$")
        if held == nil then
            return nil
        end
        local text = plain_label(held)
        if text == "" then
            return nil
        end
        return a .. " -- " .. text .. " --> " .. b
    end

    -- The edge a statement declares: its two ids either side of the side letters,
    -- the separator and its label between them, read into the flowchart edge the
    -- engine draws. `nil` answers a statement that declares no edge.
    local function architecture_edge_of(statement, line)
        local a, _, rest = statement:match("^([A-Za-z0-9_.%-]+):([LRTB])(.*)$")
        if a == nil then
            return nil
        end
        local mid, _, b = rest:match("^%s+(.-)%s+([LRTB]):([A-Za-z0-9_.%-]+)$")
        if mid == nil or mid == "" then
            return nil
        end
        local text = architecture_edge_text(a, b, core.trim(mid))
        if text == nil then
            return nil
        end
        return { line = line, statement = text }
    end

    -- Every group id that hangs off a root group, at any depth. A group none of
    -- them reaches sits in a parent cycle and so is never drawn.
    local function architecture_reachable(groups)
        local seen = {}
        for _, one in ipairs(groups) do
            if one.parent == "" then
                seen[#seen + 1] = one.id
            end
        end
        local grown = true
        while grown do
            grown = false
            for _, one in ipairs(groups) do
                if core.holds(seen, one.parent) and not core.holds(seen, one.id) then
                    seen[#seen + 1] = one.id
                    grown = true
                end
            end
        end
        return seen
    end

    -- One group's `subgraph` block: its header, then its own members and its child
    -- groups in the order the block declared them, then the `end` that closes it.
    local function architecture_group_block(group, groups, members, inside)
        local here = {}
        for _, id in ipairs(inside) do
            here[#here + 1] = id
        end
        here[#here + 1] = group.id
        local header = "subgraph " .. group.id
        if group.label ~= "" then
            header = "subgraph " .. group.id .. "[" .. group.label .. "]"
        end
        local parts = {}
        for _, one in ipairs(members) do
            if one.group == group.id then
                parts[#parts + 1] = {
                    line = one.line,
                    order = one.line,
                    seq = #parts + 1,
                    text = one.node,
                    block = nil,
                }
            end
        end
        local seq = #parts
        for _, one in ipairs(groups) do
            if one.parent == group.id and not core.holds(here, one.id) then
                seq = seq + 1
                parts[#parts + 1] = {
                    line = one.line,
                    order = one.line,
                    seq = seq,
                    text = "",
                    block = one,
                }
            end
        end
        table.sort(parts, function(left, right)
            if left.order == right.order then
                return left.seq < right.seq
            end
            return left.order < right.order
        end)
        local out = { { line = group.line, statement = header } }
        for _, part in ipairs(parts) do
            if part.block ~= nil then
                for _, one in ipairs(architecture_group_block(part.block, groups, members, here)) do
                    out[#out + 1] = one
                end
            else
                out[#out + 1] = { line = part.line, statement = part.text }
            end
        end
        out[#out + 1] = { line = group.line, statement = "end" }
        return out
    end

    -- The flowchart statements an architecture block reads: the declarations
    -- become the container tree their `in` clauses name, root members first, then
    -- every root group's block, then the edges. A statement the vocabulary does
    -- not name throws under the family the header declared, a member or group
    -- naming a group the block never declared throws naming that group, and a
    -- group declared twice throws.
    architecture_of = function(entries, family)
        local groups, members, edges = {}, {}, {}
        for _, entry in ipairs(entries) do
            local statement = entry.statement
            local line = entry.line
            local group = architecture_group_of(statement, line)
            if group ~= nil then
                for _, one in ipairs(groups) do
                    if one.id == group.id then
                        error(string.format(
                            "  line %d: %s\n  why: the group %s is declared twice",
                            line, statement, group.id
                        ), 0)
                    end
                end
                groups[#groups + 1] = group
            else
                local member = architecture_member_of(statement, line)
                local edge = nil
                if member == nil then
                    edge = architecture_edge_of(statement, line)
                end
                if member ~= nil then
                    members[#members + 1] = member
                elseif edge ~= nil then
                    edges[#edges + 1] = edge
                else
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
            end
        end
        local group_ids = {}
        for _, one in ipairs(groups) do
            group_ids[#group_ids + 1] = one.id
        end
        for _, one in ipairs(groups) do
            if one.parent ~= "" and not core.holds(group_ids, one.parent) then
                error(string.format(
                    "  line %d: %s\n  why: the group %s is not declared",
                    one.line, one.raw, one.parent
                ), 0)
            end
        end
        for _, one in ipairs(members) do
            if one.group ~= "" and not core.holds(group_ids, one.group) then
                error(string.format(
                    "  line %d: %s\n  why: the group %s is not declared",
                    one.line, one.raw, one.group
                ), 0)
            end
        end
        local reachable = architecture_reachable(groups)
        for _, one in ipairs(groups) do
            if not core.holds(reachable, one.id) then
                error(string.format(
                    "  line %d: %s\n  why: the group %s is nested inside itself",
                    one.line, one.raw, one.id
                ), 0)
            end
        end
        local out = {}
        for _, one in ipairs(members) do
            if one.group == "" then
                out[#out + 1] = { line = one.line, statement = one.node }
            end
        end
        for _, one in ipairs(groups) do
            if one.parent == "" then
                for _, part in ipairs(architecture_group_block(one, groups, members, {})) do
                    out[#out + 1] = part
                end
            end
        end
        for _, one in ipairs(edges) do
            out[#out + 1] = one
        end
        return out
    end
end
return { plain_label = plain_label, usecase_of = usecase_of, agentflow_of = agentflow_of, architecture_of = architecture_of }

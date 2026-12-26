-- Edges: the endpoint and edge matchers, and the flowchart's edge, chain, pair
-- and list readers.

local core = require("core")
local endpoints = require("endpoints")

-- A statement read as one edge: its two ends and the separator between them, or
-- nil for a statement that names no such edge. Each end answers the text it was
-- written as, bracket and all, so the label and shape it names ride the pair. The
-- target end takes the whole remainder of the statement, the way the anchored
-- grammars read it.
local function edge_of(statement, matcher)
    local from = endpoints.endpoint_at(statement)
    if from == nil then
        return nil
    end
    local rest = statement:sub(from.wide + 1)
    local sep = matcher(rest)
    if sep == nil then
        return nil
    end
    local tail = rest:sub(sep.consumed + 1)
    local to = endpoints.endpoint_at(tail)
    if to == nil or to.wide ~= #tail then
        return nil
    end
    return statement:sub(1, from.wide), tail, sep
end

-- The two ends the glyphs either side of a separator name, or nil for a
-- separator this renderer draws as no end form.
local END_PAIRS = {
    { left = "<", dash = "--", arrow = ">", right = "", from = "arrow", to = "arrow", dashed = false },
    { left = "<", dash = "--", arrow = "", right = "", from = "arrow", to = "none", dashed = false },
    { left = "o", dash = "--", arrow = "", right = "o", from = "circle", to = "circle", dashed = false },
    { left = "x", dash = "--", arrow = "", right = "x", from = "cross", to = "cross", dashed = false },
    { left = "", dash = "--", arrow = "", right = "o", from = "none", to = "circle", dashed = false },
    { left = "", dash = "--", arrow = "", right = "x", from = "none", to = "cross", dashed = false },
    { left = "o", dash = "--", arrow = ">", right = "o", from = "circle", to = "circle", dashed = false },
    { left = "x", dash = "--", arrow = ">", right = "x", from = "cross", to = "cross", dashed = false },
    { left = "o", dash = "--", arrow = ">", right = "x", from = "circle", to = "cross", dashed = false },
    { left = "<", dash = "-.-", arrow = ">", right = "", from = "arrow", to = "arrow", dashed = true },
    { left = "", dash = "-.-", arrow = "", right = "", from = "none", to = "none", dashed = true },
    { left = "o", dash = "-.", arrow = "", right = "o", from = "circle", to = "circle", dashed = true },
    { left = "x", dash = "-.", arrow = "", right = "x", from = "cross", to = "cross", dashed = true },
    { left = "o", dash = "-.-", arrow = ">", right = "", from = "circle", to = "arrow", dashed = true },
    { left = "x", dash = "-.-", arrow = ">", right = "", from = "cross", to = "arrow", dashed = true },
}

local function flow_end_pair(left, dash, arrow, right)
    for _, one in ipairs(END_PAIRS) do
        if one.left == left and one.dash == dash and one.arrow == arrow and one.right == right then
            return { from = one.from, to = one.to, dashed = one.dashed }
        end
    end
    return nil
end

-- The adjacent pairs of a statement read as a plain chain of endpoints, or nil
-- for a statement with no arrow or one whose text is not a chain of endpoints
-- alone. A separator that carries no `>` draws no head at its target.
local function flow_chain_of(statement)
    if statement:find("%-%-") == nil then
        return nil
    end
    local replaced = statement:gsub("%s*%-%-+>?%s*", "\1")
    local texts = {}
    for _, part in ipairs(core.split_row(replaced, "\1")) do
        texts[#texts + 1] = core.trim(part)
    end
    local arrowed = {}
    for arrow in statement:gmatch("%s*%-%-+(>?)%s*") do
        arrowed[#arrowed + 1] = arrow ~= ""
    end
    local ends = {}
    for _, text in ipairs(texts) do
        if text == "" then
            return nil
        end
        local one = endpoints.flow_endpoint_of(text)
        if one == nil then
            return nil
        end
        ends[#ends + 1] = one
    end
    local out = {}
    for index = 1, #ends - 1 do
        local from = ends[index]
        local to = ends[index + 1]
        out[#out + 1] = {
            from = from.id,
            to = to.id,
            label = "",
            from_label = from.label,
            to_label = to.label,
            from_shape = from.shape,
            to_shape = to.shape,
            dashed = false,
            thick = false,
            from_end = "none",
            to_end = arrowed[index] and "arrow" or "none",
        }
    end
    return out
end

-- One side of a `&` list as the endpoint texts it names, or nil when a group is
-- not an endpoint.
local function side_of(text)
    local groups = endpoints.flow_groups_of(text)
    for _, group in ipairs(groups) do
        if endpoints.flow_endpoint_of(group) == nil then
            return nil
        end
    end
    return groups
end

-- The end of each endpoint a `&` list names: the endpoints a separator can stand
-- after, read left to right.
local function list_side_ends(text)
    local ends = {}
    local at = 1
    while true do
        local one = endpoints.endpoint_at(text:sub(at))
        if one == nil then
            break
        end
        at = at + one.wide
        ends[#ends + 1] = at - 1
        local gap = text:sub(at):match("^%s*&%s*")
        if gap == nil then
            break
        end
        at = at + #gap
    end
    return ends
end

-- The separator forms a `&`-list statement may carry between its two sides, in
-- the order the reader tries them.
local LIST_FORMS = {
    { dashed = false, matcher = endpoints.sep_solid_pipe },
    { dashed = false, matcher = endpoints.sep_solid_label },
    { dashed = true, matcher = endpoints.sep_dotted_label },
    { dashed = true, matcher = endpoints.sep_dotted_pipe },
    { dashed = true, matcher = endpoints.sep_dotted },
    { dashed = false, matcher = endpoints.sep_solid_run },
}

-- The pairs a `&`-list statement declares: every endpoint on one side of its
-- separator joined to every endpoint on the other, each pair keeping the label
-- the separator writes.
local function flow_list_pairs_of(statement)
    if #endpoints.flow_groups_of(statement) < 2 then
        return nil
    end
    local ends = list_side_ends(statement)
    for _, form in ipairs(LIST_FORMS) do
        for index = #ends, 1, -1 do
            local a_end = ends[index]
            local rest = statement:sub(a_end + 1)
            local sep = form.matcher(rest)
            if sep ~= nil then
                local from_side = side_of(statement:sub(1, a_end))
                local to_side = side_of(rest:sub(sep.consumed + 1))
                if from_side ~= nil and to_side ~= nil and #from_side + #to_side >= 2 then
                    local out = {}
                    for _, from in ipairs(from_side) do
                        for _, to in ipairs(to_side) do
                            local pair = endpoints.flow_pair_of(from, to, sep.label, form.dashed)
                            if pair == nil then
                                return nil
                            end
                            out[#out + 1] = pair
                        end
                    end
                    return out
                end
            end
        end
    end
    return nil
end

-- One edge of a statement read with `matcher`, as the pair list the caller
-- reads. The first answer says the statement was that form at all, so a form
-- whose endpoints refuse the pair stops the read instead of falling through to
-- the next form.
local function edge_pairs(statement, matcher, label_of, dashed, from_end, to_end, thick)
    local a, b, sep = edge_of(statement, matcher)
    if a == nil then
        return false
    end
    local pair = endpoints.flow_pair_of(a, b, label_of(sep), dashed, from_end, to_end, thick)
    if pair == nil then
        return true, nil
    end
    return true, { pair }
end

local function sep_label(sep)
    return sep.label
end

local function sep_no_label()
    return ""
end

-- The edges one statement declares, as its adjacent pairs, or nil for a
-- statement that declares no edge. The thick, dotted and end-glyph forms are the
-- flowchart's own: a state diagram reads the statement with none of them.
local function flow_edges_of(statement, state)
    local matched, list = edge_pairs(statement, endpoints.sep_solid_pipe, sep_label, false)
    if matched then
        return list
    end
    matched, list = edge_pairs(statement, endpoints.sep_solid_label, sep_label, false)
    if matched then
        return list
    end
    if not state then
        matched, list = edge_pairs(statement, endpoints.sep_thick_pipe, sep_label, false, "none", "arrow", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, endpoints.sep_thick_label, sep_label, false, "none", "arrow", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, endpoints.sep_thick_arrow, sep_no_label, false, "none", "arrow", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, endpoints.sep_thick_headless, sep_no_label, false, "none", "none", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, endpoints.sep_dotted_label, sep_label, true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, endpoints.sep_dotted, sep_no_label, true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, endpoints.sep_dotted_pipe, sep_label, true)
        if matched then
            return list
        end
        local a, b, sep = edge_of(statement, endpoints.sep_ended)
        if a ~= nil then
            local ends = flow_end_pair(sep.left, sep.dash, sep.arrow, sep.right)
            if ends ~= nil then
                local pair = endpoints.flow_pair_of(a, b, sep.label, ends.dashed, ends.from, ends.to)
                if pair == nil then
                    return nil
                end
                return { pair }
            end
        end
        local listed = flow_list_pairs_of(statement)
        if listed ~= nil then
            return listed
        end
    end
    return flow_chain_of(statement)
end

return {
    edge_of = edge_of,
    flow_chain_of = flow_chain_of,
    flow_edges_of = flow_edges_of,
}

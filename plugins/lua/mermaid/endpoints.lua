-- Endpoints: the bracket forms a node id may carry, and the endpoint, group,
-- pair and node readers the flowchart parse uses.

local core = require("core")

-- ─── endpoints ────────────────────────────────────────────────────────────

-- The bracket forms a node id may carry: the opening and the closing text, the
-- glyph the content may not pass, and the shape the pair draws. The list runs
-- longest-first, the way the reader tries them: a `[[..]]` before a `[..]`, a
-- `[(..)]` before a `[..]`, and a slanted `[` form before the plain square
-- bracket it starts with.
local ENDPOINT_FORMS = {
    { open = "{{", close = "}}", barred = "}", shape = "hexagon" },
    { open = "[[", close = "]]", barred = "]", shape = "subroutine" },
    { open = "[(", close = ")]", barred = ")", shape = "cylinder" },
    { open = "([", close = "])", barred = "]", shape = "stadium" },
    { open = "[/", close = "/]", barred = "]", shape = "parallelogram-r" },
    { open = "[\\", close = "\\]", barred = "]", shape = "parallelogram-l" },
    { open = "[/", close = "\\]", barred = "]", shape = "trapezoid-l" },
    { open = "[\\", close = "/]", barred = "]", shape = "trapezoid-r" },
    { open = ">", close = "]", barred = "]", shape = "asym" },
    { open = "[", close = "]", barred = "]", shape = "square" },
    { open = "(", close = ")", barred = ")", shape = "round" },
    { open = "{", close = "}", barred = "}", shape = "curly" },
}

-- The bracket a node id carries, read from the text just past the id: the label
-- and shape its bracket names and the length it takes. The content never carries
-- the form's barred glyph, so `{{a}b}}` names no bracket the way the endpoint
-- grammar reads it, and a form whose close does not land at the first barred
-- glyph falls through to the next form the way the alternation does.
local function endpoint_bracket(rest)
    for _, form in ipairs(ENDPOINT_FORMS) do
        if rest:sub(1, #form.open) == form.open and #rest >= #form.open + #form.close then
            local barred_at = form.close:find(form.barred, 1, true)
            local first = rest:find(form.barred, #form.open + 1, true)
            if first ~= nil then
                local close_start = first - (barred_at - 1)
                if close_start >= #form.open + 1
                    and rest:sub(close_start, close_start + #form.close - 1) == form.close
                then
                    return {
                        label = rest:sub(#form.open + 1, close_start - 1),
                        shape = form.shape,
                        wide = close_start + #form.close - 1,
                    }
                end
            end
        end
    end
    return nil
end

-- The endpoint at the head of `text`: its id, the length it takes and the
-- bracket it carries, or nil for a text that names no endpoint.
local function endpoint_at(text)
    local id = text:match("^[A-Za-z0-9_.%-]+")
    if id == nil then
        return nil
    end
    local rest = text:sub(#id + 1)
    local bracket = endpoint_bracket(rest)
    if bracket == nil then
        return { id = id, wide = #id, label = "", shape = "" }
    end
    return { id = id, wide = #id + bracket.wide, label = bracket.label, shape = bracket.shape }
end

-- One end of an edge: its id, the label its bracket names and the shape that
-- bracket draws. A bare id carries none, so it draws the square box. `nil`
-- answers text that is not an endpoint whole.
local function flow_endpoint_of(text)
    local one = endpoint_at(text)
    if one == nil or one.wide ~= #text then
        return nil
    end
    return { id = one.id, label = one.label, shape = one.shape }
end

-- A statement's `&` groups: the text split on every `&` that stands outside a
-- bracket, paren or brace, each group trimmed. An `&` inside a label is that
-- label's own text, so it never splits.
local function flow_groups_of(text)
    local groups = {}
    local group = {}
    local depth = 0
    for _, char in ipairs(core.clusters(text)) do
        if char == "[" or char == "(" or char == "{" then
            depth = depth + 1
            group[#group + 1] = char
        elseif char == "]" or char == ")" or char == "}" then
            if depth > 0 then
                depth = depth - 1
            end
            group[#group + 1] = char
        elseif char == "&" and depth == 0 then
            groups[#groups + 1] = core.trim(table.concat(group))
            group = {}
        else
            group[#group + 1] = char
        end
    end
    groups[#groups + 1] = core.trim(table.concat(group))
    return groups
end

-- One edge as the pair record the caller reads: its two ends, the text between
-- them, the label and shape each endpoint names, whether its separator is dotted,
-- whether it is thick, and the glyph each end draws.
local function flow_pair_of(a, b, label, dashed, from_end, to_end, thick)
    local from = flow_endpoint_of(a)
    local to = flow_endpoint_of(b)
    if from == nil or to == nil then
        return nil
    end
    return {
        from = from.id,
        to = to.id,
        label = label,
        from_label = from.label,
        to_label = to.label,
        from_shape = from.shape,
        to_shape = to.shape,
        dashed = dashed,
        thick = thick or false,
        from_end = from_end or "none",
        to_end = to_end or "arrow",
    }
end

-- The nodes a bare statement declares: an endpoint, or — in a flowchart — every
-- member of a `&` list, each read as its own node. `nil` answers a statement
-- that declares no node.
local function flow_nodes_of(state, statement)
    local texts = flow_groups_of(statement)
    if state then
        texts = { statement }
    end
    local nodes = {}
    for _, text in ipairs(texts) do
        local node = flow_endpoint_of(text)
        if node == nil then
            return nil
        end
        nodes[#nodes + 1] = node
    end
    return nodes
end

-- The separator forms an edge statement may carry, in the order the reader tries
-- them. Each consumes the separator's own text and answers the label it names,
-- which is the empty string for a form that names none.
local function sep_pipe(rest, dashes)
    local label, at = rest:match("^%s*" .. dashes .. "%s*|([^|]*)|%s*()")
    if label == nil then
        return nil
    end
    return { label = label, consumed = at - 1 }
end

local function sep_solid_pipe(rest)
    return sep_pipe(rest, "%-%-+>")
end

local function sep_solid_label(rest)
    local label, at = rest:match("^%s*%-%-%s+([^-|]+)%s*%-%-+>%s*()")
    if label == nil then
        return nil
    end
    return { label = core.trim(label), consumed = at - 1 }
end

local function sep_thick_pipe(rest)
    return sep_pipe(rest, "==+>")
end

local function sep_thick_label(rest)
    local label, at = rest:match("^%s*==+%s+([^=|]+)%s*==+>%s*()")
    if label == nil then
        return nil
    end
    return { label = core.trim(label), consumed = at - 1 }
end

local function sep_thick_arrow(rest)
    local at = rest:match("^%s*==+>%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

local function sep_thick_headless(rest)
    local at = rest:match("^%s*===+%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

local function sep_dotted_label(rest)
    local label, at = rest:match("^%s*%-%.%s+([^.|%-]+)%s*%.%->%s*()")
    if label == nil then
        return nil
    end
    return { label = core.trim(label), consumed = at - 1 }
end

local function sep_dotted(rest)
    local at = rest:match("^%s*%-%.%->%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

local function sep_dotted_pipe(rest)
    return sep_pipe(rest, "%-%.%->")
end

local function sep_solid_run(rest)
    local at = rest:match("^%s*%-%-+>?%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

-- A separator that names a glyph at either end in place of the plain head: the
-- glyphs either side of the dash run, the `>` the run may carry, and an optional
-- pipe label after it.
local function sep_ended(rest)
    local at = 1 + #(rest:match("^%s*") or "")
    local left = ""
    local glyph = rest:sub(at, at)
    if glyph == "<" or glyph == "o" or glyph == "x" then
        left = glyph
        at = at + 1
    end
    local dash = nil
    local tail = rest:sub(at)
    if tail:sub(1, 2) == "--" then
        dash = "--"
        at = at + 2
    else
        local dotted = tail:match("^%-%.%-?")
        if dotted ~= nil then
            dash = dotted
            at = at + #dotted
        end
    end
    if dash == nil then
        return nil
    end
    local arrow = ""
    if rest:sub(at, at) == ">" then
        arrow = ">"
        at = at + 1
    end
    local right = ""
    glyph = rest:sub(at, at)
    if glyph == "o" or glyph == "x" then
        right = glyph
        at = at + 1
    end
    at = at + #(rest:sub(at):match("^%s*") or "")
    local label = ""
    if rest:sub(at, at) == "|" then
        local close = rest:find("|", at + 1, true)
        if close == nil then
            return nil
        end
        label = rest:sub(at + 1, close - 1)
        at = close + 1
    end
    at = at + #(rest:sub(at):match("^%s*") or "")
    return { left = left, dash = dash, arrow = arrow, right = right, label = label, consumed = at - 1 }
end

return {
    endpoint_at = endpoint_at,
    flow_endpoint_of = flow_endpoint_of,
    flow_groups_of = flow_groups_of,
    flow_pair_of = flow_pair_of,
    flow_nodes_of = flow_nodes_of,
    sep_solid_pipe = sep_solid_pipe,
    sep_solid_label = sep_solid_label,
    sep_thick_pipe = sep_thick_pipe,
    sep_thick_label = sep_thick_label,
    sep_thick_arrow = sep_thick_arrow,
    sep_thick_headless = sep_thick_headless,
    sep_dotted_label = sep_dotted_label,
    sep_dotted = sep_dotted,
    sep_dotted_pipe = sep_dotted_pipe,
    sep_solid_run = sep_solid_run,
    sep_ended = sep_ended,
}

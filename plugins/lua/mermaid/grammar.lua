-- The state grammar and the declared lines: pseudo-states, bars, notes,
-- composites and labels.

local core = require("core")
local edge_mod = require("edge")

-- ─── state grammar ─────────────────────────────────────────────────────────

-- The two glyphs a state diagram's `[*]` names: the initial pseudo-state and the
-- final one. Any other `[*]` outside a state diagram is unaccepted syntax.
local STATE_START = "●"
local STATE_FINAL = "◉"

-- The `[*]` marker a node id names, or `""` for an id that names none. A marker
-- inside a composite carries that composite's id as its prefix, so an inner
-- start is never the start its enclosing scope declared.
local function flow_pseudo_kind(name)
    if name == "__start" or name:sub(-#".__start") == ".__start" then
        return "__start"
    end
    if name == "__final" or name:sub(-#".__final") == ".__final" then
        return "__final"
    end
    return ""
end

-- The id `scope` gives a `[*]` marker: the root scope names it plainly, and a
-- composite prefixes it with its own id.
local function flow_pseudo_id(scope, which)
    if scope == "" then
        return which
    end
    return scope .. "." .. which
end

-- The statement with its `[*]` pseudo-states named in `scope`, or nil when it
-- carries one only a state diagram may write.
local function flow_mark_state(state, scope, statement)
    if state then
        local start = flow_pseudo_id(scope, "__start")
        local final = flow_pseudo_id(scope, "__final")
        if statement == "[*]" then
            return start
        elseif statement:sub(1, 3) == "[*]" then
            return (statement:gsub("%[%*%]", function() return start end))
        elseif statement:sub(-3) == "[*]" then
            return (statement:gsub("%[%*%]", function() return final end))
        elseif statement:find("[*]", 1, true) ~= nil then
            return nil
        end
        return statement
    end
    if statement:find("[*]", 1, true) ~= nil then
        return nil
    end
    return statement
end

-- The one-row bar a state annotation declares: `state <id> <<fork>>` and
-- `state <id> <<join>>` name a node their transitions enter and leave, which the
-- card draws as a double-line run instead of a box. nil answers a statement that
-- declares no bar; every other stereotype stays unaccepted syntax.
local function flow_bar_of(statement)
    local id, kind = statement:match("^state%s+([A-Za-z0-9_.%-]+)%s*<<(%a+)>>$")
    if id == nil then
        return nil
    end
    if kind ~= "fork" and kind ~= "join" then
        return nil
    end
    return { id = id, bar = kind }
end

-- The state annotation a single-line `note` names: the state it is attached to
-- and the text it shows. `note left of <id> : <text>` and `note right of <id> :
-- <text>` read alike, because the card draws the note under its state either
-- way. nil answers every other form, so such a statement stays unaccepted.
local function flow_note_of(statement)
    local kept, id, text = statement:match("^note%s+(%a+)%s+of%s+([A-Za-z0-9_.%-]+)%s*:%s*(.+)$")
    if kept == nil then
        return nil
    end
    if kept ~= "left" and kept ~= "right" then
        return nil
    end
    local shown = core.trim(text)
    if shown == "" then
        return nil
    end
    return { state = id, text = shown }
end

-- A composite state's opening token: the id `state <id> {` declares, or nil for
-- a statement that opens no composite scope.
local function flow_composite_of(statement)
    local id = statement:match("^state%s+([A-Za-z0-9_.%-]+)%s*{$")
    if id == nil then
        return nil
    end
    return { id = id }
end

-- Whether a statement is the close token of a composite scope.
local function flow_composite_end(statement)
    return statement == "}"
end

-- ─── declared lines ─────────────────────────────────────────────────────────

-- The statement split at the first colon that trails a chain of endpoints: the
-- edge text before it, and the transition label after it, trimmed. nil answers a
-- statement with no such colon, and also one whose edge text names a chain of
-- more than one transition or carries a flowchart label form: neither has a
-- single transition to hang the text on, so the statement stays unaccepted.
local function flow_label_split(state, scope, statement)
    if statement:find(":", 1, true) == nil then
        return nil
    end
    local texts = core.split_row(statement, ":")
    local last = #texts - 1
    for index = 0, last - 1 do
        local edges = core.trim(table.concat(texts, ":", 1, index + 1))
        local label = core.trim(table.concat(texts, ":", index + 2))
        local marked = flow_mark_state(state, scope, edges)
        if marked ~= nil then
            local pairs_of = edge_mod.flow_chain_of(marked)
            if pairs_of ~= nil then
                if #pairs_of ~= 1 then
                    return nil
                end
                return { edges = edges, label = label }
            end
        end
    end
    return nil
end

-- The node a state statement declares in words: the bar a `state <id> <<fork>>`
-- or `state <id> <<join>>` annotation names, the alias `state <id> as <alias>`
-- or `state "<text>" as <id>` gives a state, or the description a
-- `<id> : <text>` line trails. nil answers a statement that declares no node — the
-- transition forms among them, which keep their own readers.
local function flow_declared_of(statement)
    local bar = flow_bar_of(statement)
    if bar ~= nil then
        return { id = bar.id, label = "", bar = bar.bar }
    end
    local id, text = statement:match("^state%s+([A-Za-z0-9_.%-]+)%s+as%s+([^<>\"{}%[]+)$")
    if id ~= nil then
        local shown = core.trim(text)
        if shown ~= "" then
            return { id = id, label = shown, bar = "" }
        end
    end
    local quoted, qid = statement:match("^state%s+\"([^\"]+)\"%s+as%s+([A-Za-z0-9_.%-]+)$")
    if quoted ~= nil then
        local shown = core.trim(quoted)
        if shown ~= "" then
            return { id = qid, label = shown, bar = "" }
        end
    end
    if statement:find("%-%-") ~= nil then
        return nil
    end
    local did, dtext = statement:match("^([A-Za-z0-9_.%-]+)%s*:%s*(.+)$")
    if did == nil then
        return nil
    end
    local shown = core.trim(dtext)
    if shown == "" then
        return nil
    end
    return { id = did, label = shown, bar = "" }
end

return {
    flow_pseudo_kind = flow_pseudo_kind,
    flow_mark_state = flow_mark_state,
    flow_note_of = flow_note_of,
    flow_composite_of = flow_composite_of,
    flow_composite_end = flow_composite_end,
    flow_label_split = flow_label_split,
    flow_declared_of = flow_declared_of,
    STATE_START = STATE_START,
    STATE_FINAL = STATE_FINAL,
}

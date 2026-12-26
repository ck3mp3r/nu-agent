-- The sequence parse: the statement readers that build a block's records, and
-- `parse_sequence`.

local core = require("core")
local parse_mod = require("parse")
local lanes_mod = require("sequence.lanes")

-- One participant declaration: the id it names, the label it shows, and whether
-- the block wrote it as an `actor`. `nil` answers a statement that declares no
-- participant.
local function seq_participant_of(statement)
    local keyword, rest = lanes_mod.seq_head_of(statement, { "participant", "actor" })
    if keyword == nil then
        return nil
    end
    local id, tail = lanes_mod.seq_id_at(rest)
    if id == nil then
        return nil
    end
    local alias = ""
    if tail ~= "" then
        local held = tail:match("^%s+as%s+(.+)$")
        if held == nil then
            return nil
        end
        alias = core.trim(held)
    end
    if alias == "" then
        alias = id
    end
    return { id = id, label = alias, actor = keyword == "actor" }
end

-- One message: its two ends, the arrow the block wrote, its text, and the
-- activation suffix that rides the arrow. `nil` answers a statement that names
-- no message.
local function seq_message_of(statement)
    local from, rest = lanes_mod.seq_id_at(statement)
    if from == nil then
        return nil
    end
    local arrow = nil
    for _, token in ipairs({ "-->>", "-->", "->>", "->" }) do
        if rest:sub(1, #token) == token then
            arrow = token
            break
        end
    end
    if arrow == nil then
        return nil
    end
    rest = rest:sub(#arrow + 1)
    local active = ""
    if rest:sub(1, 1) == "+" or rest:sub(1, 1) == "-" then
        active = rest:sub(1, 1)
        rest = rest:sub(2)
    end
    local to, tail = lanes_mod.seq_id_at(rest)
    if to == nil then
        return nil
    end
    local text = ""
    if tail ~= "" then
        local held = tail:match("^:%s*(.*)$")
        if held == nil then
            return nil
        end
        text = core.trim(held)
    end
    return {
        from = from,
        to = to,
        text = text,
        dashed = arrow:sub(1, 2) == "--",
        filled = arrow:sub(-2) == ">>",
        to_active = active == "+",
        from_deactivate = active == "-",
    }
end

-- One participant lifecycle statement: its word, the id it names, and the
-- `participant`/`actor` keyword `create` and `destroy` may carry. `nil` answers a
-- statement that declares or ends no participant.
local function seq_life_of(statement)
    local word, rest = lanes_mod.seq_head_of(statement, { "activate", "deactivate", "create", "destroy" })
    if word == nil then
        return nil
    end
    local function whole_id(text)
        local held, tail = lanes_mod.seq_id_at(text)
        if held == nil or tail ~= "" then
            return nil
        end
        return held
    end
    local kw, id = "", nil
    local head, tail = lanes_mod.seq_head_of(rest, { "participant", "actor" })
    if head ~= nil then
        local held = whole_id(tail)
        if held ~= nil then
            kw = head
            id = held
        end
    end
    if id == nil then
        id = whole_id(rest)
    end
    if id == nil then
        return nil
    end
    if kw ~= "" and word ~= "create" and word ~= "destroy" then
        return nil
    end
    return { kind = word, id = id, kw = kw }
end

-- One note: the form the block wrote, the lanes it names, and its text. `nil`
-- answers a statement that names no note.
local function seq_note_of(statement)
    local over = statement:match("^note%s+over%s+(.*)$")
    if over ~= nil then
        local first, tail = lanes_mod.seq_id_at(over)
        if first ~= nil then
            local other, after = nil, tail
            local comma = tail:match("^%s*,%s*(.*)$")
            if comma ~= nil then
                local held, leftover = lanes_mod.seq_id_at(comma)
                if held ~= nil then
                    other = held
                    after = leftover
                end
            end
            local text = after:match("^%s*:%s*(.*)$")
            if text ~= nil then
                local lanes = { first }
                if other ~= nil then
                    lanes[2] = other
                end
                return { kind = "over", lanes = lanes, text = core.trim(text) }
            end
        end
    end
    local side, rest = nil, nil
    local after_note = statement:match("^note%s+(.*)$")
    if after_note ~= nil then
        local word, after = lanes_mod.seq_head_of(after_note, { "left", "right" })
        if word ~= nil then
            local tail = after:match("^of%s+(.*)$")
            if tail ~= nil then
                side = word
                rest = tail
            end
        end
    end
    if side == nil then
        return nil
    end
    local name, tail = lanes_mod.seq_id_at(rest)
    if name == nil then
        return nil
    end
    local text = tail:match("^%s*:%s*(.*)$")
    if text == nil then
        return nil
    end
    return { kind = side, lanes = { name }, text = core.trim(text) }
end

-- One frame header: the form the block opened and the text it wrote. `rect`'s
-- argument names a colour, and this renderer has no colour channel, so a `rgb`
-- or `rgba` call is read and dropped.
local function seq_frame_of(statement)
    local form, rest = lanes_mod.seq_word_of(statement, { "alt", "opt", "loop", "par", "break", "rect" })
    if form == nil then
        return nil
    end
    local written = core.trim(rest)
    local text = written
    if form == "rect" and written:sub(1, 3) == "rgb" then
        text = ""
    end
    return { form = form, text = text }
end

-- One branch divider inside a frame: the word the block wrote and the text
-- beside it. `nil` answers a statement that divides no branch.
local function seq_divider_of(statement)
    local word, rest = lanes_mod.seq_word_of(statement, { "else", "and" })
    if word == nil then
        return nil
    end
    return { word = word, text = core.trim(rest) }
end

-- The label a frame's top wall carries: the form and its text. `rect` writes no
-- keyword on its wall, so a `rect` carries its text alone.
local function seq_frame_label(form, text)
    if form == "rect" then
        return text
    end
    if text == "" then
        return form
    end
    return form .. ": " .. text
end

-- The label a branch divider carries: the branch word and its text.
local function seq_branch_label(word, text)
    if text == "" then
        return word
    end
    return word .. ": " .. text
end

-- Whether the block already named this participant.
local function seq_known(participants, id)
    for _, one in ipairs(participants) do
        if one.id == id then
            return true
        end
    end
    return false
end

-- The activation bar a lane holds open, or `nil` for a lane that holds none.
local function seq_active_of(active, id)
    for _, bar in ipairs(active) do
        if bar.id == id then
            return bar
        end
    end
    return nil
end

-- The open activations without the bar a lane closes.
local function seq_active_without(active, id)
    local out = {}
    for _, bar in ipairs(active) do
        if bar.id ~= id then
            out[#out + 1] = bar
        end
    end
    return out
end

-- Every frame open at a member's row claims that member's lanes, so an
-- enclosing frame's wall spans its nested frames' members too.
local function seq_frame_claim(body, open, lanes)
    for _, frame in ipairs(open) do
        local entry = body[frame.at + 1]
        entry.lanes = lanes_mod.seq_uniq(core.joined(entry.lanes, lanes))
    end
end

-- One lifecycle statement read into the diagram being built: a `create`
-- declares a lane whose box rides the first row that names it, `destroy` ends
-- a lifeline, and `activate`/`deactivate` open and close a bar on their own
-- rows.
local function seq_read_life(state, entry, life)
    local statement = entry.statement
    local line = entry.line
    local name = life.id
    local kind = life.kind
    local known = seq_known(state.participants, name)
    if kind == "create" then
        if known then
            lanes_mod.seq_error(line, statement, "participant already declared")
        end
        if core.holds(state.dead, name) then
            lanes_mod.seq_error(line, statement, "participant already destroyed")
        end
        state.participants[#state.participants + 1] = {
            id = name,
            label = name,
            actor = life.kw == "actor",
            created = true,
        }
        state.body[#state.body + 1] = { kind = "create", id = name }
        return
    end
    if core.holds(state.dead, name) then
        lanes_mod.seq_error(line, statement, "participant already destroyed")
    end
    if kind == "activate" then
        if seq_active_of(state.active, name) ~= nil then
            lanes_mod.seq_error(line, statement, "activation already open")
        end
        state.active[#state.active + 1] = { id = name, line = line, text = statement }
    end
    if kind == "deactivate" then
        if seq_active_of(state.active, name) == nil then
            lanes_mod.seq_error(line, statement, "no activation to close")
        end
        state.active = seq_active_without(state.active, name)
    end
    if not known then
        state.participants[#state.participants + 1] = { id = name, label = name, actor = false }
    end
    if kind == "destroy" then
        state.dead[#state.dead + 1] = name
    end
    state.body[#state.body + 1] = { kind = kind, id = name }
end

-- One message read into the diagram being built: its activation suffix opens or
-- closes a bar, both ends join the participant list, and an `autonumber` block
-- prefixes its text with the running number.
local function seq_read_message(state, entry, message)
    local statement = entry.statement
    local line = entry.line
    for _, name in ipairs({ message.from, message.to }) do
        if core.holds(state.dead, name) then
            lanes_mod.seq_error(line, statement, "participant already destroyed")
        end
    end
    if message.to_active then
        if seq_active_of(state.active, message.to) ~= nil then
            lanes_mod.seq_error(line, statement, "activation already open")
        end
        state.active[#state.active + 1] = { id = message.to, line = line, text = statement }
    end
    if message.from_deactivate then
        if seq_active_of(state.active, message.from) == nil then
            lanes_mod.seq_error(line, statement, "no activation to close")
        end
        state.active = seq_active_without(state.active, message.from)
    end
    for _, name in ipairs({ message.from, message.to }) do
        if not seq_known(state.participants, name) then
            state.participants[#state.participants + 1] = {
                id = name,
                label = name,
                actor = false,
            }
        end
    end
    local written = core.copy_of(message)
    if state.numbering then
        written.text = string.format("%d. %s", state.number, message.text)
        state.number = state.number + 1
    end
    state.messages[#state.messages + 1] = written
    state.body[#state.body + 1] = { kind = "message", message = written }
    seq_frame_claim(state.body, state.open, { written.from, written.to })
end

-- One statement read into the diagram being built. Every reader the family
-- knows runs in turn, and the first that claims the line answers it; a line no
-- reader claims rejects the block under the declared family.
local function seq_read(state, entry)
    local statement = entry.statement
    local line = entry.line
    local declared = seq_participant_of(statement)
    if declared ~= nil then
        if not seq_known(state.participants, declared.id) then
            state.participants[#state.participants + 1] = declared
        end
        return
    end
    if statement == "autonumber" then
        state.numbering = true
        return
    end
    local frame = seq_frame_of(statement)
    if frame ~= nil then
        state.body[#state.body + 1] = {
            kind = "frame_top",
            label = seq_frame_label(frame.form, frame.text),
            lanes = {},
        }
        state.open[#state.open + 1] = {
            form = frame.form,
            at = #state.body - 1,
            line = line,
            text = statement,
        }
        return
    end
    if statement == "end" then
        if #state.open == 0 then
            lanes_mod.seq_error(line, statement, "no frame is open here")
        end
        state.open[#state.open] = nil
        state.body[#state.body + 1] = { kind = "frame_bottom" }
        return
    end
    local divider = seq_divider_of(statement)
    if divider ~= nil then
        if #state.open == 0 then
            lanes_mod.seq_error(line, statement, "no frame is open here")
        end
        local form = state.open[#state.open].form
        local paired = (divider.word == "else" and form == "alt")
            or (divider.word == "and" and form == "par")
        if not paired then
            lanes_mod.seq_error(line, statement, "no " .. form .. " frame is open here")
        end
        state.body[#state.body + 1] = {
            kind = "frame_div",
            label = seq_branch_label(divider.word, divider.text),
        }
        return
    end
    local life = seq_life_of(statement)
    if life ~= nil then
        seq_read_life(state, entry, life)
        return
    end
    local note = seq_note_of(statement)
    if note ~= nil then
        for _, name in ipairs(note.lanes) do
            if not seq_known(state.participants, name) then
                state.participants[#state.participants + 1] = {
                    id = name,
                    label = name,
                    actor = false,
                }
            end
        end
        state.body[#state.body + 1] = { kind = "note", note = note }
        seq_frame_claim(state.body, state.open, note.lanes)
        return
    end
    local message = seq_message_of(statement)
    if message == nil then
        lanes_mod.seq_error(line, statement, "not a recognizable sequence statement")
    end
    seq_read_message(state, entry, message)
end

-- The diagram a sequence block declares: its participants in first-seen order,
-- its messages in source order, and the body a card draws. A block this renderer
-- does not accept throws, carrying the statement it rejected (or, where the
-- cause is a bar or frame left open, the line and statement that opened it) and
-- the reason.
local function parse_sequence(content)
    local statements = parse_mod.statements_of(content)
    if #statements == 0 then
        error("  line 1\n  why: empty source", 0)
    end
    local head = statements[1].statement
    local head_line = statements[1].line
    if head ~= "sequenceDiagram" and head ~= "sequence" then
        error(string.format("  line %d: %s\n  why: unknown family", head_line, head), 0)
    end
    local state = {
        participants = {},
        messages = {},
        body = {},
        open = {},
        active = {},
        dead = {},
        numbering = false,
        number = 1,
    }
    for index = 2, #statements do
        seq_read(state, statements[index])
    end
    if #state.open > 0 then
        local frame = state.open[#state.open]
        lanes_mod.seq_error(frame.line, frame.text, frame.form .. " frame never closed")
    end
    if #state.active > 0 then
        local bar = state.active[1]
        lanes_mod.seq_error(bar.line, bar.text, "activation never closed")
    end
    if #state.participants == 0 then
        lanes_mod.seq_error(head_line, head, "no participants declared")
    end
    -- A created participant's box stands on the row of the message that first
    -- names it. A created participant no message names still draws: its box
    -- stands on the `create` row itself.
    local anchors = {}
    for _, participant in ipairs(state.participants) do
        if participant.created then
            local anchored = false
            for _, one in ipairs(state.messages) do
                if one.from == participant.id or one.to == participant.id then
                    anchored = true
                    break
                end
            end
            anchors[participant.id] = anchored
        end
    end
    for _, entry in ipairs(state.body) do
        if entry.kind == "create" then
            entry.anchored = anchors[entry.id] or false
        end
    end
    return {
        participants = state.participants,
        messages = state.messages,
        body = state.body,
    }
end

return {
    parse_sequence = parse_sequence,
}

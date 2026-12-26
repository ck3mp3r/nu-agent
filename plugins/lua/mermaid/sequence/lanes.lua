-- The lane ladder: the labels, reaches and pitches the lanes are laid out by, and
-- the small shared readers the sequence modules build on: list copy and dedupe,
-- the family's reject, and the id and word readers.

local core = require("core")

-- The cells two participant boxes keep between them once the lanes have
-- compacted, and the pitch two lanes stand at while the card can still spend
-- it.
local SEQ_GUTTER = 1
local SEQ_SPACING = 12

-- The cells a box keeps either side of its label: two while the card can pay
-- for them, and one on the tight rung.
local SEQ_PADDING = 2
local SEQ_PADDING_TIGHT = 1
-- A list's items, copied: a plan's walls are the walls open when it was made,
-- never the walls a later frame widens.
local function seq_list_of(list)
    local out = {}
    for index, one in ipairs(list) do
        out[index] = one
    end
    return out
end

-- A list without its repeated items, in first-seen order.
local function seq_uniq(list)
    local out = {}
    for _, one in ipairs(list) do
        if not core.holds(out, one) then
            out[#out + 1] = one
        end
    end
    return out
end

-- The reject every sequence reader shares: the statement as written, its
-- physical line, and the reason.
local function seq_error(line, statement, why)
    error(string.format("  line %d: %s\n  why: %s", line, statement, why), 0)
end

-- The name a block may write for a participant or a message end, read from the
-- start of `text`: it starts with a letter, a digit or `_` and never ends with
-- `-`. The answer is the longest such name and the text after it, or `nil` for
-- a text that opens no name.
local function seq_id_at(text)
    if text:sub(1, 1):match("[A-Za-z0-9_]") == nil then
        return nil
    end
    local best = 1
    local at = 2
    while at <= #text and text:sub(at, at):match("[A-Za-z0-9_.%-]") ~= nil do
        if text:sub(at, at):match("[A-Za-z0-9_.]") ~= nil then
            best = at
        end
        at = at + 1
    end
    return text:sub(1, best), text:sub(best + 1)
end

-- The first of `words` that opens `statement`, with the text after the blank
-- that follows it. A word opens a statement only when a blank or the end of the
-- line stands after it, so `participant` is not the frame form `par`.
local function seq_word_of(statement, words)
    for _, word in ipairs(words) do
        if statement:sub(1, #word) == word then
            local rest = statement:sub(#word + 1)
            if rest == "" or rest:match("^%s") ~= nil then
                return word, rest
            end
        end
    end
    return nil, nil
end

-- The same, for the forms whose keyword is always followed by more text.
local function seq_head_of(statement, words)
    for _, word in ipairs(words) do
        if statement:sub(1, #word) == word then
            local tail = statement:sub(#word + 1):match("^%s+(.*)$")
            if tail ~= nil then
                return word, tail
            end
        end
    end
    return nil, nil
end

-- A participant box: the label with its padding either side, and the cells
-- between its lifeline (the label's middle) and either border.
local function seq_reach(label, padding)
    local span = core.cell_length(label)
    local box = span + 2 * padding
    local left = padding + math.floor((span - 1) / 2)
    return { left = left, right = box - 1 - left }
end

-- The pitch between two neighbouring lanes: the room their boxes need plus the
-- gutter, or the comfortable pitch while the card can pay for it.
local function seq_pitches(labels, comfortable, padding)
    local pitches = {}
    for index = 1, #labels - 1 do
        local here = seq_reach(labels[index], padding)
        local next_one = seq_reach(labels[index + 1], padding)
        local floor = here.right + 1 + SEQ_GUTTER + next_one.left
        local pitch = floor
        if comfortable then
            pitch = math.max(SEQ_SPACING, floor)
        end
        pitches[#pitches + 1] = pitch
    end
    return pitches
end

-- Lane x: the first box's label centre, then one pitch per neighbour.
local function seq_centers(labels, comfortable, padding)
    local centers = { seq_reach(labels[1], padding).left }
    for _, pitch in ipairs(seq_pitches(labels, comfortable, padding)) do
        centers[#centers + 1] = centers[#centers] + pitch
    end
    return centers
end

-- The row a lane set occupies: the last box's right border plus the cell after
-- it.
local function seq_span(labels, centers, padding)
    return centers[#centers] + seq_reach(labels[#labels], padding).right + 1
end

-- A lane set as the card draws it: the labels it shows, the column each is
-- centred on, the row they occupy, and the padding their boxes keep.
local function seq_lane_set(labels, centers, padding)
    return {
        labels = labels,
        centers = centers,
        span = seq_span(labels, centers, padding),
        padding = padding,
    }
end

-- A message text cut to the cells it may cross, or `""` when the row has none.
local function seq_text_cut(text, budget)
    if budget < 2 then
        return ""
    end
    return core.label_cut(text, budget)
end

-- The label a tight box shows: the name's first cell.
local function seq_tight_labels(labels)
    local out = {}
    for index, label in ipairs(labels) do
        out[index] = core.cell_slice(label, 1, 1)
    end
    return out
end

-- The lanes a shared label budget buys: every label cut to it, then the compact
-- spacing that cut allows.
local function seq_lanes_at(labels, budget, padding)
    local cut = {}
    for index, label in ipairs(labels) do
        cut[index] = core.label_cut(label, budget)
    end
    return seq_lane_set(cut, seq_centers(cut, false, padding), padding)
end

-- The lanes for a card of this width, degraded in order: comfortable spacing,
-- then the compact one, then a shared label budget cut with `…` down to two
-- cells, and finally the tight rung that spends the padding too.
local function seq_lanes(labels, width)
    for _, comfortable in ipairs({ true, false }) do
        local lanes = seq_lane_set(labels, seq_centers(labels, comfortable, SEQ_PADDING), SEQ_PADDING)
        if lanes.span <= width then
            return lanes
        end
    end
    local longest = 0
    for _, label in ipairs(labels) do
        longest = math.max(longest, core.cell_length(label))
    end
    local budget = math.max(math.min(longest, width), 2)
    while budget > 2 do
        local lanes = seq_lanes_at(labels, budget, SEQ_PADDING)
        if lanes.span <= width then
            return lanes
        end
        budget = budget - 1
    end
    local compact = seq_lanes_at(labels, 2, SEQ_PADDING)
    if compact.span <= width then
        return compact
    end
    local tight = seq_tight_labels(labels)
    return seq_lane_set(tight, seq_centers(tight, false, SEQ_PADDING_TIGHT), SEQ_PADDING_TIGHT)
end

-- The lane order: the first message's sender sits leftmost and the rest keep the
-- order the block first named them, so the first arrow is never drawn backwards.
local function seq_ordered(participants, messages)
    if #messages == 0 then
        return participants
    end
    local lead = messages[1].from
    local out = {}
    for _, one in ipairs(participants) do
        if one.id == lead then
            out[#out + 1] = one
        end
    end
    for _, one in ipairs(participants) do
        if one.id ~= lead then
            out[#out + 1] = one
        end
    end
    return out
end

-- The label each box shows: an `actor` declaration carries the one-cell `☺` face
-- before its name.
local function seq_labels(participants)
    local out = {}
    for index, one in ipairs(participants) do
        if one.actor then
            out[index] = "☺ " .. one.label
        else
            out[index] = one.label
        end
    end
    return out
end

-- The lane index each participant id answers.
local function seq_lane_of(participants)
    local lane_of = {}
    for index, one in ipairs(participants) do
        lane_of[one.id] = index - 1
    end
    return lane_of
end

return {
    seq_list_of = seq_list_of,
    seq_uniq = seq_uniq,
    seq_error = seq_error,
    seq_id_at = seq_id_at,
    seq_word_of = seq_word_of,
    seq_head_of = seq_head_of,
    seq_reach = seq_reach,
    seq_text_cut = seq_text_cut,
    seq_lanes = seq_lanes,
    seq_ordered = seq_ordered,
    seq_labels = seq_labels,
    seq_lane_of = seq_lane_of,
}

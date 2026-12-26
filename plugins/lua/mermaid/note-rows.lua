-- State note rows: the need, cells, plate, tail and split of a note list.

local core = require("core")
local draw_mod = require("draw")

-- ─── state note rows ───────────────────────────────────────────────────────

-- The widest `note: ` row a group of notes draws, its prefix and the cell of
-- padding either side of it included, and nothing at all for a block that holds
-- none.
local function flow_note_need(texts)
    if #texts == 0 then
        return 0
    end
    local widest = 0
    for _, text in ipairs(texts) do
        local wide = core.cell_length(text) + 8
        if wide > widest then
            widest = wide
        end
    end
    return widest
end

-- The cells a state's band gives it: its box's own width, or the width of a note
-- row it carries when that is wider.
local function flow_note_cells(wide, texts)
    return math.max(wide, flow_note_need(texts))
end

-- One `note: <text>` row drawn into `room` cells. A text too wide for them is cut
-- with `…`.
local function flow_note_row(text, room)
    return "note: " .. core.label_cut(text, math.max(room - 6, 1))
end

-- A state's note rows, drawn from `start` down, a cell in from the box's left
-- wall and inside the cells its `span`-wide state's band gives it.
local function flow_note_plate(grid, texts, left, start, span, full)
    local cells = flow_note_cells(span, texts)
    local out = grid
    local row = start
    for _, text in ipairs(texts) do
        out = draw_mod.flow_text(out, flow_note_row(text, cells - 2), left + 1, row, false, full)
        row = row + 1
    end
    return out
end

-- The free notes: the notes naming an id no line declares, standing below every
-- band and every rail, one row each, a cell in from the card's left edge.
local function flow_note_tail(grid, texts, start, full)
    local out = grid
    local row = start
    for _, text in ipairs(texts) do
        out = draw_mod.flow_text(out, flow_note_row(text, full - 2), 1, row, false, full)
        row = row + 1
    end
    return out
end

-- The notes a block attaches, split by whether the id a note names is one the
-- scope draws: `of` holds the texts of each state's notes in source order, and
-- `free` the notes naming an id no line declares.
local function flow_notes_split(notes, names)
    local of = {}
    local free = {}
    for _, note in ipairs(notes) do
        if core.holds(names, note.state) then
            local held = of[note.state] or {}
            held[#held + 1] = note.text
            of[note.state] = held
        else
            free[#free + 1] = note.text
        end
    end
    return { of = of, free = free }
end

return {
    flow_note_need = flow_note_need,
    flow_note_cells = flow_note_cells,
    flow_note_plate = flow_note_plate,
    flow_note_tail = flow_note_tail,
    flow_notes_split = flow_notes_split,
}

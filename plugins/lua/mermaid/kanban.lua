-- The kanban family: the kanban parse and its card.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local ladder = require("ladder")

local parse_kanban, render_kanban = (function()
    -- The text a column or card line's trailing `@{ ... }` metadata leaves: the
    -- block dropped where the line writes it at its end, the text unchanged where
    -- it does not.
    local function kanban_drop_meta(text)
        local written = core.trim(text)
        if written:sub(-1) ~= "}" then
            return written
        end
        local at = 1
        while true do
            local found = written:find("@{", at, true)
            if found == nil then
                return written
            end
            local body = written:sub(found + 2, #written - 1)
            if body:find("}", 1, true) == nil then
                return core.trim(written:sub(1, found - 1))
            end
            at = found + 1
        end
    end

    -- One column or card line: its `@{ key: value, ... }` suffix accepts and draws
    -- nothing, a quoted text loses its quotes and `id["Label"]` draws its label.
    -- `bad` answers a line with no label left, or one that opens a foreign shape's
    -- brackets.
    local function kanban_node_of(text)
        local written = kanban_drop_meta(text)
        local quoted = written:match('^"([^"]*)"$')
        if quoted ~= nil then
            if quoted == "" then
                return { bad = true }
            end
            return { label = quoted }
        end
        local _, label = written:match('^([A-Za-z0-9_.%-]+)%["([^"]*)"%]$')
        if label ~= nil then
            return { label = label }
        end
        if written == "" then
            return { bad = true }
        end
        local lead = written:sub(1, 2)
        for _, form in ipairs({ "((", "{{", ")(", "))", "[[", "[(", "[/", "[\\" }) do
            if lead == form then
                return { bad = true }
            end
        end
        return { label = written }
    end

    -- The record a kanban block declares: its columns in declaration order, each
    -- with the card texts it carries in authored order. Depth-1 lines name the
    -- columns and deeper lines the cards of the column before them; a card that
    -- lands off its column's one nesting level rejects.
    local function parse_kanban(content)
        local stripped = core.strip_frontmatter(content)
        local dropped = #core.lines_of(content) - #core.lines_of(stripped)
        local body = {}
        for index, line in ipairs(core.lines_of(stripped)) do
            local raw = core.trim_right((line:gsub("\t", "    ")))
            local text = core.trim(raw)
            if text ~= "" and text:sub(1, 2) ~= "%%" then
                body[#body + 1] = {
                    line = index + dropped,
                    indent = #raw - #text,
                    text = text,
                }
            end
        end
        if #body == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local head = body[1]
        local family = core.first_word(head.text)
        if family ~= "kanban" then
            error(string.format("  line %d: %s\n  why: unknown family", head.line, family), 0)
        end
        if #body == 1 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", head.line, head.text
            ), 0)
        end
        local base = nil
        for index = 2, #body do
            if base == nil or body[index].indent < base then
                base = body[index].indent
            end
        end
        local columns = {}
        local step = 0
        for index = 2, #body do
            local row = body[index]
            local line = row.line
            local text = row.text
            local indent = row.indent - base
            local node = kanban_node_of(text)
            if node.bad then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, text, family
                ), 0)
            end
            local label = node.label
            if indent == 0 then
                columns[#columns + 1] = { name = label, cards = {} }
            elseif #columns == 0 then
                error(string.format(
                    "  line %d: %s\n  why: the card %s jumps more than one level",
                    line, text, label
                ), 0)
            else
                if step == 0 then
                    step = indent
                end
                if indent ~= step then
                    error(string.format(
                        "  line %d: %s\n  why: the card %s jumps more than one level",
                        line, text, label
                    ), 0)
                end
                local held = columns[#columns]
                held.cards[#held.cards + 1] = label
            end
        end
        return { columns = columns }
    end

    -- Every line one column box carries: its name and its cards.
    local function kanban_texts_of(column)
        local texts = { column.name }
        for _, card in ipairs(column.cards) do
            texts[#texts + 1] = card
        end
        return texts
    end

    -- The longest line one column carries, its name or any of its cards.
    local function kanban_longest(plan)
        local longest = 1
        for _, column in ipairs(plan.columns) do
            for _, text in ipairs(kanban_texts_of(column)) do
                local span = core.cell_length(text)
                if span > longest then
                    longest = span
                end
            end
        end
        return longest
    end

    -- The span one column box draws at the label budget `cut`: its longest line and
    -- a blank either side, never narrower than the narrowest box body.
    local function kanban_span(column, cut)
        local longest = 1
        for _, text in ipairs(kanban_texts_of(column)) do
            local span = core.cell_length(core.label_cut(text, cut))
            if span > longest then
                longest = span
            end
        end
        local body = math.max(longest + 2, draw_mod.FLOW_BODY_MIN)
        return body + 2
    end

    -- One card's lines at the label budget `cut`: the column boxes left to right,
    -- one blank between bands, each band as wide as the longest line its own column
    -- carries, the column name the title row and one member row per card under it.
    local function kanban_lines(plan, cut)
        local total = #plan.columns - 1
        for _, column in ipairs(plan.columns) do
            total = total + kanban_span(column, cut)
        end
        local height = 1
        for _, column in ipairs(plan.columns) do
            local tall = 3 + #column.cards
            if tall > height then
                height = tall
            end
        end
        local grid = draw_mod.grid_new(height, total)
        local left = 0
        for _, column in ipairs(plan.columns) do
            local span = kanban_span(column, cut)
            local rows = {}
            for _, card in ipairs(column.cards) do
                rows[#rows + 1] = { kind = "text", text = core.label_cut(card, span - 4) }
            end
            grid = draw_box.flow_rows_box(
                grid, left, 0, span, core.label_cut(column.name, span - 4), rows, false, total
            )
            left = left + span + 1
        end
        local out = {}
        for _, row in ipairs(grid) do
            out[#out + 1] = core.trim_right(table.concat(row))
        end
        while #out > 0 and out[#out] == "" do
            table.remove(out)
        end
        return out
    end

    -- Whether every line of a drawing fits the card after its trailing blanks drop.
    local function kanban_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if core.cell_length(core.trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a kanban block: the label budget shrunk until the drawing fits
    -- the card, every line held to the width, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    local function render_kanban(content, width)
        local ok, plan = pcall(parse_kanban, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local cut = kanban_longest(plan)
        local lines = kanban_lines(plan, cut)
        while not kanban_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = kanban_lines(plan, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_kanban, render_kanban
end)()

return {
    parse_kanban = parse_kanban,
    render_kanban = render_kanban,
}

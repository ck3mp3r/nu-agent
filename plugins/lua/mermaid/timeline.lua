-- The timeline family: the timeline parse and its card.

local core = require("core")
local parse_mod = require("parse")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local ladder = require("ladder")

local parse_timeline, render_timeline = (function()
    -- The statement keywords outside this round's timeline body: a line that opens
    -- with one rejects under the family rather than reading as a period.
    local TIMELINE_FOREIGN = { "classDef", "class", "style", "linkStyle" }

    -- The record a timeline block declares: its periods in declaration order, each
    -- with the event rows written on its line, split on `:` and trimmed. Every
    -- reject names the statement as written, its physical line, and the family the
    -- header declared.
    local function parse_timeline(content)
        local statements = parse_mod.statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        if header ~= "timeline" then
            error(string.format(
                "  line %d: %s\n  why: unknown family", header_line, core.first_word(header)
            ), 0)
        end
        local periods = {}
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local skip = statement == "title" or statement:sub(1, 6) == "title "
                or statement == "section" or statement:sub(1, 8) == "section "
            if not skip then
                if statement:sub(1, 1) == ":" then
                    error(string.format(
                        "  line %d: %s\n  why: the period is missing before the :",
                        line, statement
                    ), 0)
                end
                if core.holds(TIMELINE_FOREIGN, core.first_word(statement)) then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable timeline statement",
                        line, statement
                    ), 0)
                end
                local parts = {}
                for _, one in ipairs(core.split_row(statement, ":")) do
                    parts[#parts + 1] = core.trim(one)
                end
                local events = {}
                for at = 2, #parts do
                    if parts[at] ~= "" then
                        events[#events + 1] = parts[at]
                    end
                end
                periods[#periods + 1] = { period = parts[1], events = events }
            end
        end
        if #periods == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", header_line, header
            ), 0)
        end
        return { periods = periods }
    end

    -- Every line one period's column carries: its period text and its events.
    local function timeline_texts_of(column)
        local texts = { column.period }
        for _, event in ipairs(column.events) do
            texts[#texts + 1] = event
        end
        return texts
    end

    -- The longest line one period's column carries, its period text or any of its
    -- events.
    local function timeline_longest(plan)
        local longest = 1
        for _, column in ipairs(plan.periods) do
            for _, text in ipairs(timeline_texts_of(column)) do
                local span = core.cell_length(text)
                if span > longest then
                    longest = span
                end
            end
        end
        return longest
    end

    -- The span one period's column band draws at the label budget `cut`: its
    -- longest line and a blank either side, never narrower than the narrowest box
    -- body.
    local function timeline_span(column, cut)
        local longest = 1
        for _, text in ipairs(timeline_texts_of(column)) do
            local span = core.cell_length(core.label_cut(text, cut))
            if span > longest then
                longest = span
            end
        end
        local body = math.max(longest + 2, draw_mod.FLOW_BODY_MIN)
        return body + 2
    end

    -- One card's lines at the label budget `cut`: the period columns left to right,
    -- one blank between bands, each band as wide as the longest line its own column
    -- carries, the period in a header box over plain text rows of the events the
    -- column declares, the walls closed past its last event row.
    local function timeline_lines(plan, cut)
        local total = #plan.periods - 1
        for _, column in ipairs(plan.periods) do
            total = total + timeline_span(column, cut)
        end
        local height = 1
        for _, column in ipairs(plan.periods) do
            local tall = 3
            if #column.events > 0 then
                tall = 4 + #column.events
            end
            if tall > height then
                height = tall
            end
        end
        local grid = draw_mod.grid_new(height, total)
        local left = 0
        for _, column in ipairs(plan.periods) do
            local span = timeline_span(column, cut)
            local last = left + span - 1
            local events = column.events
            grid = draw_box.flow_box(
                grid, left, 0, span, core.label_cut(column.period, span - 4), "square", false, total
            )
            if #events > 0 then
                for index, event in ipairs(events) do
                    local y = 3 + index - 1
                    grid = draw_mod.grid_put(grid, left, y, "│")
                    grid = draw_mod.grid_put(grid, last, y, "│")
                    grid = draw_mod.flow_text(
                        grid, core.label_cut(event, span - 4), left + 2, y, false, total
                    )
                end
                local bottom = 3 + #events
                for at = 1, span - 2 do
                    grid = draw_mod.grid_put(grid, left + at, bottom, "─")
                end
                grid = draw_mod.grid_put(grid, left, bottom, "└")
                grid = draw_mod.grid_put(grid, last, bottom, "┘")
            end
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
    local function timeline_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if core.cell_length(core.trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a timeline block: the label budget shrunk until the drawing fits
    -- the card, every line held to the width, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    local function render_timeline(content, width)
        local ok, plan = pcall(parse_timeline, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local cut = timeline_longest(plan)
        local lines = timeline_lines(plan, cut)
        while not timeline_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = timeline_lines(plan, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_timeline, render_timeline
end)()

return {
    parse_timeline = parse_timeline,
    render_timeline = render_timeline,
}

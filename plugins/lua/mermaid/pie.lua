-- The pie family: the pie parse and its card.

local core = require("core")

local parse_pie, render_pie = (function()
    -- The narrowest bar track a row draws once its track, its name and its numbers
    -- all fit, and the cells every row spends outside its track, its label and its
    -- numbers: the two brackets and the two single spaces.
    local PIE_TRACK_MIN = 8
    local PIE_ROW_FIXED = 4

    -- The statements of a pie block: trimmed, the `%%` comments and the blanks
    -- dropped. A pie row is one line, so nothing is split further, and each
    -- statement keeps the 1-based physical line it was written on.
    local function pie_statements_of(content)
        local body = core.strip_frontmatter(content)
        local dropped = #core.lines_of(content) - #core.lines_of(body)
        local out = {}
        for index, line in ipairs(core.lines_of(body)) do
            local statement = core.trim(line)
            if statement ~= "" and statement:sub(1, 2) ~= "%%" then
                out[#out + 1] = { line = index + dropped, statement = statement }
            end
        end
        return out
    end

    -- The title a header declares, `""` for a bare `pie`. `nil` answers a header
    -- this renderer does not accept — `pie showData`, styling, or any other word
    -- after the family keyword.
    local function pie_title_of(header)
        if header:sub(1, 3) ~= "pie" then
            return nil
        end
        local rest = header:sub(4)
        if rest == "" then
            return ""
        end
        local tail = rest:match("^%s+title(.*)$")
        if tail == nil then
            return nil
        end
        if tail == "" then
            return ""
        end
        local _, text = tail:match("^(%s+)(.*)$")
        if text == nil then
            return nil
        end
        return core.trim(text)
    end

    -- The value a pie row names, read from the text after its colon, or `nil` for a
    -- text that is no number.
    local function pie_value_of(text)
        local value = text:match("^%s*:%s*(%-?%d+%.%d+)$")
        if value == nil then
            value = text:match("^%s*:%s*(%-?%d+)$")
        end
        return value
    end

    -- One row: the label it names and the value it carries, or the reason the line
    -- names no row. A line with no colon, an empty label, or a value that is not a
    -- number names no row, and so does a value below zero.
    local function pie_row_of(statement)
        local label, value = nil, nil
        if statement:sub(1, 1) == '"' then
            local close = statement:find('"', 2, true)
            if close ~= nil then
                value = pie_value_of(statement:sub(close + 1))
                if value ~= nil then
                    label = statement:sub(1, close)
                end
            end
        end
        if label == nil then
            for at = 1, #statement - 1 do
                local held = pie_value_of(statement:sub(at + 1))
                if held ~= nil then
                    label = statement:sub(1, at)
                    value = held
                    break
                end
            end
        end
        if label == nil then
            return { why = "not a pie row" }
        end
        local written = core.trim(label)
        local span = core.cell_length(written)
        local quoted = span > 1 and written:sub(1, 1) == '"' and written:sub(-1) == '"'
        local text = written
        if quoted then
            if span > 2 then
                text = core.trim(core.cell_slice(written, 2, span - 1))
            else
                text = ""
            end
        end
        if text == "" then
            return { why = "the label is empty" }
        end
        local number = tonumber(value)
        if number == nil then
            return { why = "the value is not a number" }
        end
        if number < 0 then
            return { why = "the value is negative" }
        end
        return { label = text, value = number, text = value }
    end

    -- The chart a pie block declares: its title and its rows in source order. A
    -- block this renderer does not accept throws, carrying the line it rejected and
    -- the reason.
    local function parse_pie(content)
        local statements = pie_statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local title = pie_title_of(header)
        if title == nil then
            error(string.format("  line %d: %s\n  why: not a pie header", header_line, header), 0)
        end
        local rows = {}
        for index = 2, #statements do
            local row = pie_row_of(statements[index].statement)
            if row.why ~= nil then
                error(string.format(
                    "  line %d: %s\n  why: %s",
                    statements[index].line, statements[index].statement, row.why
                ), 0)
            end
            rows[#rows + 1] = row
        end
        if #rows == 0 then
            error(string.format(
                "  line %d: %s\n  why: no rows declared",
                header_line, header
            ), 0)
        end
        return { title = title, rows = rows }
    end

    -- One glyph repeated `count` times.
    local function pie_run(ch, count)
        local out = {}
        for index = 1, count do
            out[index] = ch
        end
        return table.concat(out)
    end

    -- The percent a row holds of the sum, floored, so the drawn shares never add
    -- past a hundred.
    local function pie_pct(row, sum)
        if sum <= 0 then
            return 0
        end
        return math.floor((row.value * 100) / sum)
    end

    -- The percent in its parentheses: the widest form of a row's derived share.
    local function pie_tail(row, sum)
        return string.format(" (%d%%)", pie_pct(row, sum))
    end

    -- The numbers a row spends: the value as written and its percent of the sum.
    local function pie_numbers(row, sum)
        return row.text .. pie_tail(row, sum)
    end

    -- The numbers cut to the cells a card has left. The percent is derived from the
    -- values, so it yields before the value as written does.
    local function pie_numbers_cut(row, sum, budget)
        local text = row.text
        local tail = pie_tail(row, sum)
        local pct = string.format("%d", pie_pct(row, sum))
        if core.cell_length(text) + core.cell_length(tail) <= budget then
            return text .. tail
        end
        local shown = core.label_cut(text, budget)
        for _, form in ipairs({ tail, "(" .. pct .. "%)", pct .. "%" }) do
            local room = budget - core.cell_length(form)
            if room >= 1 and core.cell_length(text) > room then
                shown = core.label_cut(text, room) .. form
                break
            end
        end
        return shown
    end

    -- The track one value fills: `▮` for every whole cell of its share, the rest of
    -- the track blank.
    local function pie_track(row, sum, cells)
        local filled = 0
        if sum > 0 then
            filled = math.floor((cells * row.value) / sum)
        end
        return pie_run("▮", filled) .. pie_run(" ", cells - filled)
    end

    -- One drawn bar row: the bracketed track, the label, and the numbers.
    local function pie_bar(row, sum, label, number, cells)
        return "[" .. pie_track(row, sum, cells) .. "] " .. label .. " " .. number
    end

    -- A row too narrow for a track, a name and a number: the picture survives
    -- longest, so the track takes what the name and the value's one cut cell leave.
    local function pie_line_tiny(row, sum, width)
        local track = width - PIE_ROW_FIXED - 2
        if track >= 1 then
            return pie_bar(row, sum, "…", "…", track)
        end
        local written = row.label
        if width >= 3 then
            return core.label_cut(written, width - 2) .. " …"
        end
        return core.label_cut(written, width)
    end

    -- One bar row at this width: the track takes what the label and the numbers
    -- leave, never less than the minimum, and a card too narrow for all three
    -- degrades its parts instead of drawing past the width it was given.
    local function pie_line(row, sum, width)
        local written = row.label
        local number = pie_numbers(row, sum)
        local room = width - core.cell_length(written) - core.cell_length(number) - PIE_ROW_FIXED
        if room >= PIE_TRACK_MIN then
            return pie_bar(row, sum, written, number, room)
        end
        local available = width - PIE_TRACK_MIN - PIE_ROW_FIXED
        if available < 2 then
            return pie_line_tiny(row, sum, width)
        end
        local label, shown
        if available > core.cell_length(written) then
            label = written
            shown = pie_numbers_cut(row, sum, available - core.cell_length(written))
        else
            local budget = math.max(available - (core.cell_length(pie_tail(row, sum)) + 1), 1)
            label = core.label_cut(written, math.min(budget, core.cell_length(written)))
            local left = available - core.cell_length(label)
            if core.cell_length(number) <= left then
                shown = number
            else
                shown = pie_numbers_cut(row, sum, left)
            end
        end
        local track = width - PIE_ROW_FIXED - core.cell_length(label) - core.cell_length(shown)
        return pie_bar(row, sum, label, shown, math.max(track, PIE_TRACK_MIN))
    end

    -- The card for a pie block: the title line when the header declares one, then
    -- one bar row per entry in source order, each scaled to the value sum.
    local function render_pie(content, width)
        local ok, parsed = pcall(parse_pie, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local rows = parsed.rows
        local sum = 0
        for _, row in ipairs(rows) do
            sum = sum + row.value
        end
        local bars = {}
        for index, row in ipairs(rows) do
            bars[index] = pie_line(row, sum, width)
        end
        local title = parsed.title
        if title == "" then
            return table.concat(bars, "\n")
        end
        local prefix = "Title: "
        local room = width - core.cell_length(prefix)
        local line
        if room >= 1 then
            line = prefix .. core.label_cut(title, room)
        else
            line = core.label_cut(title, width)
        end
        local out = { line }
        for _, bar in ipairs(bars) do
            out[#out + 1] = bar
        end
        return table.concat(out, "\n")
    end

    return parse_pie, render_pie
end)()

return {
    parse_pie = parse_pie,
    render_pie = render_pie,
}

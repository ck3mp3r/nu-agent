-- Core helpers: the viewport width, text and list primitives, grapheme
-- clusters, and the verbatim fallback card.

-- ─── core ───────────────────────────────────────────────────────────────────

-- A width the host has not published reads as the default: the bridge answers 0
-- until a surface publishes one, and a renderer must never divide a card by it.
local function normalize_width(width)
    if width <= 0 then
        return 80
    end
    return width
end

-- The viewport width the card is drawn into. The one bridge call in this script:
-- everything below takes the width as a parameter, so a test can drive it.
local function read_width()
    return normalize_width(ui.width())
end

-- The text without the whitespace at either end: the six characters the Nushell
-- `str trim` drops.
local function trim(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- The text without the whitespace at its end.
local function trim_right(text)
    return (text:gsub("%s+$", ""))
end

-- The source's lines, one per row. An empty source has no line at all, and a
-- trailing newline does not open one; each line loses its own closing carriage
-- return.
local function lines_of(text)
    local lines = {}
    if text == "" then
        return lines
    end
    local start = 1
    while true do
        local index = text:find("\n", start, true)
        if index == nil then
            lines[#lines + 1] = text:sub(start)
            break
        end
        local line = text:sub(start, index - 1)
        if line:sub(-1) == "\r" then
            line = line:sub(1, -2)
        end
        lines[#lines + 1] = line
        start = index + 1
    end
    if text:sub(-1) == "\n" then
        table.remove(lines)
    end
    return lines
end

-- `text` split on every `separator`: an empty part is a part too, so `a;;b`
-- answers three parts, the middle one empty.
local function split_row(text, separator)
    local parts = {}
    local start = 1
    while true do
        local index = text:find(separator, start, true)
        if index == nil then
            parts[#parts + 1] = text:sub(start)
            break
        end
        parts[#parts + 1] = text:sub(start, index - 1)
        start = index + #separator
    end
    return parts
end

-- A statement's first token: the text up to the first space, which is what names
-- the block's family.
local function first_word(statement)
    return statement:match("^[^ ]*")
end

-- Whether a list holds `value`.
local function holds(list, value)
    for _, one in ipairs(list) do
        if one == value then
            return true
        end
    end
    return false
end

-- A record's fields, copied: a reader that would write to a record it was handed
-- writes to a copy instead, so a node stays what the block declared it.
local function copy_of(record)
    local out = {}
    for key, value in pairs(record) do
        out[key] = value
    end
    return out
end

-- The largest number of a list: a layout only asks where the list is not empty.
local function largest(numbers)
    local top = numbers[1]
    for index = 2, #numbers do
        if numbers[index] > top then
            top = numbers[index]
        end
    end
    return top
end

-- The cells a Nushell range `from..<to` walks. A range that runs upward answers the
-- cells between them and an empty one answers none, but a start past the end walks
-- back down — `2..<1` is the one-cell range `[2]` there — so a layout that writes a
-- cell per step writes that cell too.
local function nu_range(from, to)
    local out = {}
    if from == to then
        return out
    end
    local step = 1
    if from > to then
        step = -1
    end
    for value = from, to - step, step do
        out[#out + 1] = value
    end
    return out
end

-- One list's items followed by another's.
local function joined(list, other)
    local out = {}
    for _, one in ipairs(list) do
        out[#out + 1] = one
    end
    for _, one in ipairs(other) do
        out[#out + 1] = one
    end
    return out
end

-- ─── graphemes ──────────────────────────────────────────────────────────────

-- A codepoint that rides the cluster before it: a combining mark, a variation
-- selector, an emoji skin-tone modifier, or the zero width joiner.
local function joins_previous(code)
    return (code >= 0x0300 and code <= 0x036F)
        or (code >= 0x1AB0 and code <= 0x1AFF)
        or (code >= 0x1DC0 and code <= 0x1DFF)
        or (code >= 0x20D0 and code <= 0x20FF)
        or (code >= 0xFE00 and code <= 0xFE2F)
        or (code >= 0x1F3FB and code <= 0x1F3FF)
        or (code >= 0xE0100 and code <= 0xE01EF)
        or code == 0x200D
end

-- A regional indicator: the two halves of a flag pair up, so a second one rides
-- the first.
local function is_regional(code)
    return code >= 0x1F1E6 and code <= 0x1F1FF
end

-- The text's clusters. A card counts cells in clusters, so a family emoji joined
-- by zero width joiners is one cell and the card never draws half a character.
local function clusters(text)
    local cells = {}
    if utf8.len(text) == nil then
        for index = 1, #text do
            cells[#cells + 1] = text:sub(index, index)
        end
        return cells
    end
    local start_byte = nil
    local join_next = false
    local lone_regional = false
    for position, code in utf8.codes(text) do
        local absorbs = start_byte ~= nil
            and (join_next or joins_previous(code) or (lone_regional and is_regional(code)))
        if absorbs then
            join_next = code == 0x200D
            lone_regional = false
        else
            if start_byte ~= nil then
                cells[#cells + 1] = text:sub(start_byte, position - 1)
            end
            start_byte = position
            join_next = code == 0x200D
            lone_regional = is_regional(code)
        end
    end
    if start_byte ~= nil then
        cells[#cells + 1] = text:sub(start_byte)
    end
    return cells
end

-- The cells the text occupies.
local function cell_length(text)
    return #clusters(text)
end

-- The cells `first` through `last`, both ends included.
local function cell_slice(text, first, last)
    return table.concat(clusters(text), "", first, last)
end

-- ─── render core ────────────────────────────────────────────────────────────

-- The verbatim fallback: say the source was not rendered, then print it as it
-- arrived, one row per line. An unknown dialect is never silently empty. The
-- width goes unused, and the parameter stays: it is every renderer's signature.
local function fallback_card(content, width)
    local card = { "mermaid: unrendered — source follows" }
    for _, line in ipairs(lines_of(content)) do
        card[#card + 1] = line
    end
    return table.concat(card, "\n")
end

-- The source without a leading YAML frontmatter block: an open `---` line, any
-- body, and the `---` line that closes it are dropped, so the block reads from
-- the statement after them. An open line with no closing line is not frontmatter:
-- the source comes back unchanged and the open line reads as an ordinary
-- statement.
local function strip_frontmatter(content)
    local lines = lines_of(content)
    if #lines == 0 or trim(lines[1]) ~= "---" then
        return content
    end
    local close = nil
    for index = 2, #lines do
        if trim(lines[index]) == "---" then
            close = index
            break
        end
    end
    if close == nil then
        return content
    end
    local body = {}
    for index = close + 1, #lines do
        body[#body + 1] = lines[index]
    end
    return table.concat(body, "\n")
end

-- A label cut to a budget of cells, the last cell of it being `…`. The budget is
-- the cells the label may occupy, and the cut is never empty: with two cells or
-- more one label character survives beside the `…`, so a narrow card still names
-- the box it drew; with one cell the `…` stands alone, which still says text was
-- dropped.
local function label_cut(label, budget)
    if cell_length(label) <= budget then
        return label
    end
    if budget <= 1 then
        return "…"
    end
    return cell_slice(label, 1, budget - 1) .. "…"
end

-- The statements a block's family is read from: one per line, each line split on
-- `;`, trimmed, the empty ones and the `%%` comment lines dropped. Each statement
-- carries the 1-based physical source line it was written on, so a header reject
-- names the line the header sits on and not the top of the block. A leading
-- frontmatter block is dropped first, and the lines it took still count.
local function family_statements(content)
    local body = strip_frontmatter(content)
    local dropped = #lines_of(content) - #lines_of(body)
    local statements = {}
    for index, line in ipairs(lines_of(body)) do
        local statement = trim(line)
        if statement ~= "" and statement:sub(1, 2) ~= "%%" then
            for _, part in ipairs(split_row(statement, ";")) do
                local trimmed = trim(part)
                if trimmed ~= "" then
                    statements[#statements + 1] = {
                        line = index + dropped,
                        statement = trimmed,
                    }
                end
            end
        end
    end
    return statements
end

return {
    normalize_width = normalize_width,
    read_width = read_width,
    trim = trim,
    trim_right = trim_right,
    lines_of = lines_of,
    split_row = split_row,
    first_word = first_word,
    holds = holds,
    copy_of = copy_of,
    largest = largest,
    nu_range = nu_range,
    joined = joined,
    clusters = clusters,
    cell_length = cell_length,
    cell_slice = cell_slice,
    fallback_card = fallback_card,
    strip_frontmatter = strip_frontmatter,
    label_cut = label_cut,
    family_statements = family_statements,
}

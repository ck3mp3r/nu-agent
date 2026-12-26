-- The treeview family: the treeview parse and its card.

local core = require("core")
local ladder = require("ladder")

local parse_treeview, render_treeview = (function()
    -- The text a node's trailing `icon(name)` suffix leaves: the suffix dropped
    -- where the line writes it at its end, the text unchanged where it does not.
    local function treeview_drop_icon(text)
        local start = 1
        while true do
            local at = text:find("icon(", start, true)
            if at == nil then
                return text
            end
            local close = text:find(")", at + 5, true)
            if close ~= nil and core.trim(text:sub(close + 1)) == "" then
                return text:sub(1, at - 1)
            end
            start = at + 1
        end
    end

    -- Whether a character may stand in a `:::class` suffix's name.
    local function treeview_class_char(ch)
        return ch ~= "" and ch:match("^[A-Za-z0-9_.%-]$") ~= nil
    end

    -- The text a node's trailing `:::class` suffix leaves: the suffix dropped
    -- where the line writes it at its end, the text unchanged where it does not.
    local function treeview_drop_class(text)
        local at = #text
        while at >= 1 and treeview_class_char(text:sub(at, at)) do
            at = at - 1
        end
        if at == #text or at < 3 or text:sub(at - 2, at) ~= ":::" then
            return text
        end
        return text:sub(1, at - 3)
    end

    -- One node line split into its label and its description: the `## text` after
    -- the label rides the row under it, the `:::class` and `icon(name)` suffixes
    -- accept and draw nothing, and a quoted label loses its quotes. A line with no
    -- label left, or one that opens a foreign shape's brackets, answers `bad`.
    local function treeview_node_of(text)
        local rest = core.trim(text)
        local desc = ""
        local marked = rest:find("##", 1, true)
        if marked ~= nil then
            desc = core.trim(rest:sub(marked + 2))
            rest = core.trim(rest:sub(1, marked - 1))
        end
        local trimmed = rest
        while true do
            local before = trimmed
            trimmed = core.trim(treeview_drop_icon(trimmed))
            trimmed = core.trim(treeview_drop_class(trimmed))
            if trimmed == before then
                break
            end
        end
        local label = trimmed
        local quoted = trimmed:match('^"([^"]*)"$')
        if quoted ~= nil then
            label = quoted
        end
        if label == "" then
            return { bad = true }
        end
        local lead = label:sub(1, 2)
        if lead == "((" or lead == "{{" or lead == ")(" or lead == "))" then
            return { bad = true }
        end
        return { label = label, desc = desc }
    end

    -- One line of a box-drawing input: the depth its connector column names and the
    -- node text after the connector. `nil` answers a line that carries no
    -- connector. The depth is the prefix's byte length over four, truncated, plus
    -- one — the way the Nushell reader counts the column, where a rail cell stands
    -- three bytes tall and a blank cell one.
    local function treeview_boxed_of(text)
        local cells = core.clusters(text)
        local at = 1
        local deep = 0
        while at + 3 <= #cells do
            local cell = cells[at]
            local rail = cell == "│" or cell == "┃" or cell == " "
            if rail
                and cells[at + 1] == " "
                and cells[at + 2] == " "
                and cells[at + 3] == " "
            then
                deep = deep + #cell + 3
                at = at + 4
            else
                break
            end
        end
        local connector = cells[at]
        if connector ~= "├" and connector ~= "└" and connector ~= "┣" and connector ~= "┗" then
            return nil
        end
        at = at + 1
        local dashes = 0
        while cells[at] == "─" or cells[at] == "━" do
            dashes = dashes + 1
            at = at + 1
        end
        if dashes == 0 or at > #cells then
            return nil
        end
        return {
            depth = math.floor(deep / 4) + 1,
            text = core.trim(table.concat(cells, "", at, #cells)),
        }
    end

    -- The record a treeView block declares: its nodes in declaration order, each
    -- with the label and description it draws, the depth it sits at, the index of
    -- its parent, and whether a later sibling stands at its level. Both input modes
    -- build the one record: the indentation mode reads depth from the relative
    -- indentation (tabs expanded first), the box-drawing mode from the connector
    -- column.
    local function parse_treeview(content)
        local stripped = core.strip_frontmatter(content)
        local dropped = #core.lines_of(content) - #core.lines_of(stripped)
        local body = {}
        for index, line in ipairs(core.lines_of(stripped)) do
            local raw = core.trim_right((line:gsub("\t", "    ")))
            local text = core.trim(raw)
            if text ~= "" and text:sub(1, 2) ~= "%%" then
                body[#body + 1] = { line = index + dropped, raw = raw, text = text }
            end
        end
        if #body == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local head = body[1]
        local family = core.first_word(head.text)
        if family ~= "treeView" and family ~= "treeView-beta" then
            error(string.format("  line %d: %s\n  why: unknown family", head.line, family), 0)
        end
        if #body == 1 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", head.line, head.text
            ), 0)
        end
        local base = nil
        for index = 2, #body do
            local indent = #body[index].raw - #body[index].text
            if base == nil or indent < base then
                base = indent
            end
        end
        local rows = {}
        for index = 2, #body do
            local row = body[index]
            rows[#rows + 1] = {
                line = row.line,
                text = row.text,
                indent = (#row.raw - #row.text) - base,
                full = row.raw:sub(base + 1),
            }
        end
        local boxed = false
        for _, row in ipairs(rows) do
            if treeview_boxed_of(row.full) ~= nil then
                boxed = true
                break
            end
        end
        local nodes = {}
        local indents = {}
        local step = 0
        for _, row in ipairs(rows) do
            local line = row.line
            local text = row.text
            local depth = 0
            local written = text
            if boxed then
                local parsed = treeview_boxed_of(row.full)
                if parsed == nil then
                    if #nodes > 0 then
                        error(string.format(
                            "  line %d: %s\n  why: not a recognizable %s statement",
                            line, text, family
                        ), 0)
                    end
                else
                    depth = parsed.depth
                    written = parsed.text
                end
            end
            local node = treeview_node_of(written)
            if node.bad then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, text, family
                ), 0)
            end
            local label = node.label
            local jumped = false
            if #nodes == 0 then
                depth = 0
                indents = { row.indent }
            elseif not boxed then
                local last = indents[#indents]
                if row.indent > last then
                    if step == 0 then
                        step = row.indent - last
                    end
                    jumped = (row.indent - last) ~= step
                    depth = #indents
                    indents[#indents + 1] = row.indent
                elseif row.indent == last then
                    depth = #indents - 1
                else
                    local held = nil
                    for at, one in ipairs(indents) do
                        if one == row.indent then
                            held = at - 1
                        end
                    end
                    if held == nil then
                        jumped = true
                    else
                        depth = held
                        local kept = {}
                        for at = 1, depth + 1 do
                            kept[at] = indents[at]
                        end
                        indents = kept
                    end
                end
            end
            if jumped then
                error(string.format(
                    "  line %d: %s\n  why: the node %s jumps more than one level",
                    line, text, label
                ), 0)
            end
            local prev = 0
            if #nodes > 0 then
                prev = nodes[#nodes].depth
            end
            if #nodes > 0 and depth > prev + 1 then
                error(string.format(
                    "  line %d: %s\n  why: the node %s jumps more than one level",
                    line, text, label
                ), 0)
            end
            local parent = -1
            if depth > 0 then
                for at, one in ipairs(nodes) do
                    if one.depth == depth - 1 then
                        parent = at - 1
                    end
                end
            end
            nodes[#nodes + 1] = {
                label = label,
                desc = node.desc,
                depth = depth,
                parent = parent,
            }
        end
        local later = {}
        for index, one in ipairs(nodes) do
            local next_depth = nil
            for at = index + 1, #nodes do
                if nodes[at].depth <= one.depth then
                    next_depth = nodes[at].depth
                    break
                end
            end
            later[index] = next_depth ~= nil and next_depth == one.depth
        end
        for index, one in ipairs(nodes) do
            one.later = later[index]
        end
        return { nodes = nodes, family = family }
    end

    -- The rows one tree draws: the root bare, then one row per node in declaration
    -- order, its ancestor rails and its `├─ ` or `└─ ` connector before the label
    -- the width leaves room for, and a description's own row under its label where
    -- the node carries one.
    local function treeview_lines(plan, width)
        local nodes = plan.nodes
        local out = {}
        for _, held in ipairs(nodes) do
            local depth = held.depth
            local chain = {}
            local at = held.parent
            while at > 0 do
                table.insert(chain, 1, at)
                at = nodes[at + 1].parent
            end
            local rails = ""
            for _, one in ipairs(chain) do
                if nodes[one + 1].later then
                    rails = rails .. "│ "
                else
                    rails = rails .. "  "
                end
            end
            local prefix = rails
            if depth > 0 then
                if held.later then
                    prefix = prefix .. "├─ "
                else
                    prefix = prefix .. "└─ "
                end
            end
            -- The room the width leaves the label: the prefix spends its own byte
            -- length, the way the Nushell reader prices it — a rail cell is three
            -- bytes wide there.
            local room = math.max(width - #prefix, 1)
            out[#out + 1] = prefix .. core.label_cut(held.label, room)
            if held.desc ~= "" then
                local pad = rails
                if depth > 0 then
                    pad = pad .. "   "
                end
                local dro = math.max(width - #pad, 1)
                out[#out + 1] = pad .. core.label_cut(held.desc, dro)
            end
        end
        return out
    end

    -- The card for a treeView block: one row per node, each held to the width, and
    -- the verbatim source for a block this renderer does not accept — the parse
    -- throws at the line it rejects.
    local function render_treeview(content, width)
        local ok, plan = pcall(parse_treeview, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local out = {}
        for index, row in ipairs(treeview_lines(plan, width)) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_treeview, render_treeview
end)()

return {
    parse_treeview = parse_treeview,
    render_treeview = render_treeview,
}

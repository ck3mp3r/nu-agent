-- The mindmap family: the mindmap parse and its card.

local core = require("core")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local ladder = require("ladder")

local parse_mindmap, render_mindmap = (function()
    -- The text a node's trailing `::icon(...)` suffix leaves: the suffix dropped
    -- where the line writes it at its end, the text unchanged where it does not.
    local function mindmap_drop_icon(text)
        local start = 1
        while true do
            local at = text:find("::icon(", start, true)
            if at == nil then
                return text
            end
            local close = text:find(")", at + 7, true)
            if close ~= nil and core.trim(text:sub(close + 1)) == "" then
                return text:sub(1, at - 1)
            end
            start = at + 1
        end
    end

    -- The node one line names: its id, the label the card shows and the shape the
    -- box draws. A line that names no node this renderer draws — an empty text, or
    -- a shape outside the accepted forms — answers a record carrying `bad`.
    local function mindmap_node_of(text)
        local written = core.trim(mindmap_drop_icon(core.trim(text)))
        if written == "" then
            return { bad = true }
        end
        local lead = written:sub(1, 2)
        if lead == "((" or lead == "{{" or lead == ")(" or lead == "))" then
            return { bad = true }
        end
        local bare = ""
        if written:sub(1, 1) == "(" and written:sub(-1) == ")" then
            bare = core.trim(core.cell_slice(written, 2, core.cell_length(written) - 1))
        end
        local shape = ""
        local inner = written
        if bare ~= "" then
            shape = "round"
            inner = bare
        end
        local id, label = inner:match('^([A-Za-z0-9_.%-]+)%["([^"]*)"%]$')
        if id ~= nil then
            return { id = id, label = label, shape = shape }
        end
        local quoted = inner:match('^"([^"]*)"$')
        if quoted ~= nil then
            return { id = quoted, label = quoted, shape = shape }
        end
        return { id = inner, label = inner, shape = shape }
    end

    -- The tree record of one node and the entries that name it as their parent, in
    -- authored order.
    local function mindmap_tree(node, entries)
        local kids = {}
        for _, one in ipairs(entries) do
            if one.parent == node.id then
                kids[#kids + 1] = one
            end
        end
        table.sort(kids, function(left, right) return left.order < right.order end)
        local children = {}
        for _, one in ipairs(kids) do
            local below = {}
            for _, held in ipairs(entries) do
                if held.id ~= one.id then
                    below[#below + 1] = held
                end
            end
            children[#children + 1] = mindmap_tree(one, below)
        end
        return {
            id = node.id,
            label = node.label,
            shape = node.shape,
            children = children,
        }
    end

    -- The tree a mindmap block declares: the first body line is the root, and each
    -- later line nests one level deeper where it is indented deeper than the line
    -- before it, stays a sibling where it is indented the same, and closes nesting
    -- where it is indented less. The step between two levels is the first nesting's
    -- indent, so a line that jumps more than that rejects, as does a line that
    -- lands between two levels.
    local function parse_mindmap(content)
        local stripped = core.strip_frontmatter(content)
        local dropped = #core.lines_of(content) - #core.lines_of(stripped)
        local body = {}
        for index, raw in ipairs(core.lines_of(stripped)) do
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
        if family ~= "mindmap" then
            error(string.format("  line %d: %s\n  why: unknown family", head.line, family), 0)
        end
        if #body == 1 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", head.line, head.text
            ), 0)
        end
        local entries = {}
        local chain = {}
        local indents = {}
        local step = 0
        local prev_indent = 0
        local prev_depth = 0
        local order = 0
        for index = 2, #body do
            local row = body[index]
            local line = row.line
            local indent = row.indent
            local text = row.text
            local parsed = mindmap_node_of(text)
            if parsed.bad then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable mindmap statement", line, text
                ), 0)
            end
            if #entries == 0 then
                entries[1] = {
                    id = parsed.id,
                    label = parsed.label,
                    shape = parsed.shape,
                    parent = "",
                    order = 0,
                }
                chain = { parsed.id }
                indents = { indent }
                prev_indent = indent
                prev_depth = 0
                order = 1
            else
                local depth = 0
                local jumped = false
                if indent > prev_indent then
                    if step == 0 then
                        step = indent - prev_indent
                    end
                    jumped = (indent - prev_indent) ~= step
                    depth = prev_depth + 1
                elseif indent == prev_indent then
                    depth = prev_depth
                else
                    local held = nil
                    for at, one in ipairs(indents) do
                        if one > indent then
                            held = at - 1
                            break
                        end
                    end
                    if held == nil then
                        jumped = true
                    else
                        depth = held
                    end
                end
                if not jumped and depth == 0 then
                    jumped = true
                end
                if jumped then
                    error(string.format(
                        "  line %d: %s\n  why: the node %s jumps more than one level",
                        line, text, parsed.label
                    ), 0)
                end
                local parent = chain[depth]
                local known = false
                for _, one in ipairs(entries) do
                    if one.id == parsed.id then
                        known = true
                        break
                    end
                end
                if not known then
                    entries[#entries + 1] = {
                        id = parsed.id,
                        label = parsed.label,
                        shape = parsed.shape,
                        parent = parent,
                        order = order,
                    }
                    order = order + 1
                end
                local kept = {}
                for at = 1, depth do
                    kept[at] = chain[at]
                end
                kept[#kept + 1] = parsed.id
                chain = kept
                local kept_indents = {}
                for at = 1, depth do
                    kept_indents[at] = indents[at]
                end
                kept_indents[#kept_indents + 1] = indent
                indents = kept_indents
                prev_indent = indent
                prev_depth = depth
            end
        end
        local rest = {}
        for index = 2, #entries do
            rest[#rest + 1] = entries[index]
        end
        return mindmap_tree(entries[1], rest)
    end

    -- The longest label the tree carries.
    local function mindmap_longest(node)
        local longest = core.cell_length(node.label)
        for _, child in ipairs(node.children) do
            local below = mindmap_longest(child)
            if below > longest then
                longest = below
            end
        end
        return longest
    end

    -- One node followed by its subtree, first-seen order.
    local function mindmap_preorder(node)
        local out = { node }
        for _, child in ipairs(node.children) do
            for _, held in ipairs(mindmap_preorder(child)) do
                out[#out + 1] = held
            end
        end
        return out
    end

    -- The nodes of one side: the root's children of that parity in authored order,
    -- each with its own subtree in first-seen order.
    local function mindmap_side_of(kids, parity)
        local out = {}
        for index, one in ipairs(kids) do
            if (index - 1) % 2 == parity then
                for _, held in ipairs(mindmap_preorder(one)) do
                    out[#out + 1] = held
                end
            end
        end
        return out
    end

    -- The width one box takes: its label between the two walls, never narrower
    -- than five.
    local function mindmap_box_width(shape, label)
        local span = core.cell_length(label) + 4 + draw_box.flow_shape_extra(shape)
        if span < 5 then
            return 5
        end
        return span
    end

    -- One side's boxes, stacked from `start` down at three rows each.
    local function mindmap_stack(nodes, cut, start)
        local out = {}
        local at = start
        for _, node in ipairs(nodes) do
            local label = core.label_cut(node.label, cut)
            out[#out + 1] = {
                top = at,
                wide = mindmap_box_width(node.shape, label),
                label = label,
                shape = node.shape,
            }
            at = at + 3
        end
        return out
    end

    -- One side's rail: a turn off the root's wall at the root's middle row, a
    -- vertical run down the side, and a joint on each stacked box's middle row
    -- reached by a run from that box's wall.
    local function mindmap_rail(grid, boxes, rail, wall, edge_of, leftward)
        local out = grid
        local last = ((#boxes - 1) * 3) + 5
        for row = 1, last do
            out = draw_mod.grid_put(out, rail, row, "│")
        end
        for at = math.min(rail, wall) + 1, math.max(rail, wall) - 1 do
            out = draw_mod.grid_put(out, at, 1, "─")
        end
        local turn = "┐"
        if leftward then
            turn = "┌"
        end
        out = draw_mod.grid_put(out, rail, 1, turn)
        for index = 1, #boxes do
            local box = boxes[index]
            local mid = box.top + 1
            local last_one = index == #boxes
            local joint
            if leftward then
                joint = "┤"
                if last_one then
                    joint = "┘"
                end
            else
                joint = "├"
                if last_one then
                    joint = "└"
                end
            end
            out = draw_mod.grid_put(out, rail, mid, joint)
            local from = rail + 1
            local to = edge_of - 1
            if leftward then
                from = box.wide
                to = rail - 1
            end
            for at = from, to do
                out = draw_mod.grid_put(out, at, mid, "─")
            end
        end
        return out
    end

    -- One card's lines at the label budget `cut`: the root box on its top-centre
    -- band, the left column and its rail, the right column and its rail.
    local function mindmap_lines(root, cut)
        local kids = root.children
        local left_boxes = mindmap_stack(mindmap_side_of(kids, 0), cut, 4)
        local right_boxes = mindmap_stack(mindmap_side_of(kids, 1), cut, 4)
        local root_label = core.label_cut(root.label, cut)
        local root_w = mindmap_box_width(root.shape, root_label)
        local lw = 0
        for _, box in ipairs(left_boxes) do
            if box.wide > lw then
                lw = box.wide
            end
        end
        local rw = 0
        for _, box in ipairs(right_boxes) do
            if box.wide > rw then
                rw = box.wide
            end
        end
        local rail_l = -1
        local root_x = 0
        if #left_boxes > 0 then
            rail_l = lw + 1
            root_x = lw + 3
        end
        local rail_r = -1
        local right_x = 0
        if #right_boxes > 0 then
            rail_r = root_x + root_w + 1
            right_x = rail_r + 2
        end
        local total = root_w
        if #right_boxes > 0 then
            total = right_x + rw
        elseif #left_boxes > 0 then
            total = root_x + root_w
        end
        local tall = math.max(#left_boxes, #right_boxes)
        local height = 3
        if tall > 0 then
            height = 4 + (3 * tall)
        end
        local grid = draw_mod.grid_new(height, total)
        grid = draw_box.flow_box(grid, root_x, 0, root_w, root_label, root.shape, false, total)
        for _, box in ipairs(left_boxes) do
            grid = draw_box.flow_box(grid, 0, box.top, box.wide, box.label, box.shape, false, total)
        end
        for _, box in ipairs(right_boxes) do
            grid = draw_box.flow_box(grid, right_x, box.top, box.wide, box.label, box.shape, false, total)
        end
        if #left_boxes > 0 then
            grid = mindmap_rail(grid, left_boxes, rail_l, root_x, 0, true)
        end
        if #right_boxes > 0 then
            grid = mindmap_rail(grid, right_boxes, rail_r, root_x + root_w - 1, right_x, false)
        end
        local out = {}
        for index, row in ipairs(grid) do
            out[index] = core.trim_right(table.concat(row))
        end
        return out
    end

    -- Whether every line of a drawing fits the card after its trailing blanks drop.
    local function mindmap_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if core.cell_length(core.trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a mindmap block: the label budget shrunk until the drawing fits
    -- the card, every line then held to the width, and the verbatim source for a
    -- block this renderer does not accept — the parse throws at the line it rejects.
    local function render_mindmap(content, width)
        local ok, parsed = pcall(parse_mindmap, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local cut = mindmap_longest(parsed)
        local lines = mindmap_lines(parsed, cut)
        while not mindmap_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = mindmap_lines(parsed, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_mindmap, render_mindmap
end)()

return {
    parse_mindmap = parse_mindmap,
    render_mindmap = render_mindmap,
}

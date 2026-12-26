-- The gitgraph family: the gitgraph parse and its card.

local core = require("core")
local parse_mod = require("parse")
local draw_mod = require("draw")
local ladder = require("ladder")

local parse_gitgraph, render_gitgraph = (function()
    -- The `id: "…"` an attribute list names, or `""` where it names none.
    local function gitgraph_attr(attrs, name)
        local search = name .. ":"
        local at = 1
        while true do
            local found = attrs:find(search, at, true)
            if found == nil then
                return ""
            end
            local p = found + #search
            while attrs:sub(p, p):match("%s") do
                p = p + 1
            end
            if attrs:sub(p, p) == '"' then
                local close = attrs:find('"', p + 1, true)
                if close ~= nil then
                    return attrs:sub(p + 1, close - 1)
                end
            end
            at = found + 1
        end
    end

    -- The attribute list without every `key: value` pair the key names: a text key
    -- takes a quoted text and a word key takes the non-blank run after its colon.
    local function gitgraph_attr_strip(text, key, quoted)
        local out = text
        local search = key .. ":"
        local at = 1
        while true do
            local found = out:find(search, at, true)
            if found == nil then
                return out
            end
            local p = found + #search
            while out:sub(p, p):match("%s") do
                p = p + 1
            end
            local stop = nil
            if quoted then
                if out:sub(p, p) == '"' then
                    local close = out:find('"', p + 1, true)
                    if close ~= nil then
                        stop = close
                    end
                end
            else
                local q = p
                while q <= #out and not out:sub(q, q):match("%s") do
                    q = q + 1
                end
                if q > p then
                    stop = q - 1
                end
            end
            if stop == nil then
                at = found + 1
            else
                out = out:sub(1, found - 1) .. out:sub(stop + 1)
                at = found
            end
        end
    end

    -- Whether every attribute of one statement is a `key: value` pair of the keys
    -- the statement kind accepts: `id` and `tag` carry text, `type` and `order`
    -- take a word or a number. `false` answers any other text on the line, and any
    -- key outside the kind's own list.
    local function gitgraph_attrs_ok(attrs, keys)
        local rest = core.trim(attrs)
        for _, key in ipairs(keys) do
            local quoted = key == "id" or key == "tag"
            rest = core.trim(gitgraph_attr_strip(rest, key, quoted))
        end
        return rest == ""
    end

    -- The name a `keyword <name>` statement carries, or `nil` where the statement
    -- is that keyword with no bare name after it.
    local function gitgraph_name_after(statement, keyword)
        local rest = statement:match("^" .. keyword .. "%s+(.+)$")
        if rest == nil or rest:match("^[A-Za-z0-9_.%-]+$") == nil then
            return nil
        end
        return rest
    end

    -- The branch a `merge <name> [<attrs>]` statement names and the attribute text
    -- after it, or `nil` for a statement that merges nothing.
    local function gitgraph_merge_of(statement)
        local after = statement:match("^merge%s+(.+)$")
        if after == nil then
            return nil
        end
        local name, tail = after:match("^([A-Za-z0-9_.%-]+)(.*)$")
        if name == nil then
            return nil
        end
        if tail == "" then
            return { name = name, attrs = "" }
        end
        local attrs = tail:match("^%s+(.+)$")
        if attrs == nil then
            return nil
        end
        return { name = name, attrs = core.trim(attrs) }
    end

    -- The record a gitgraph block declares: its branches in first-seen order —
    -- `main` first, each with the column its rail starts at and the last column it
    -- reaches — and its commit and merge events in declaration order, one per
    -- column. Every reject names the statement as written, its physical line, and
    -- the family the header declared.
    local function parse_gitgraph(content)
        local statements = parse_mod.statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = core.first_word(header)
        if family ~= "gitGraph" and family ~= "gitgraph" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local names = { "main" }
        local starts = { main = 0 }
        local ends = { main = 0 }
        local current = "main"
        local events = {}
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local col = #events
            local opened = gitgraph_name_after(statement, "branch")
            local switched = gitgraph_name_after(statement, "checkout")
            local merged = gitgraph_merge_of(statement)
            if statement == "commit" or statement:sub(1, 7) == "commit " then
                local attrs = ""
                if #statement > 6 then
                    attrs = core.trim(statement:sub(7))
                end
                if not gitgraph_attrs_ok(attrs, { "id", "tag", "type", "order" }) then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                ends[current] = math.max(ends[current], col)
                events[#events + 1] = {
                    col = col,
                    branch = current,
                    kind = "commit",
                    from = "",
                    id = gitgraph_attr(attrs, "id"),
                    tag = gitgraph_attr(attrs, "tag"),
                }
            elseif opened ~= nil then
                if core.holds(names, opened) then
                    error(string.format(
                        "  line %d: %s\n  why: the branch %s is declared twice",
                        line, statement, opened
                    ), 0)
                end
                names[#names + 1] = opened
                starts[opened] = col
                ends[opened] = col
                ends[current] = math.max(ends[current], col)
                current = opened
            elseif switched ~= nil then
                if not core.holds(names, switched) then
                    error(string.format(
                        "  line %d: %s\n  why: the branch %s is not declared",
                        line, statement, switched
                    ), 0)
                end
                current = switched
            elseif merged ~= nil then
                if not gitgraph_attrs_ok(merged.attrs, { "id" }) then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                if not core.holds(names, merged.name) then
                    error(string.format(
                        "  line %d: %s\n  why: the branch %s is not declared",
                        line, statement, merged.name
                    ), 0)
                end
                ends[current] = math.max(ends[current], col)
                ends[merged.name] = math.max(ends[merged.name], col)
                events[#events + 1] = {
                    col = col,
                    branch = current,
                    kind = "merge",
                    from = merged.name,
                    id = gitgraph_attr(merged.attrs, "id"),
                    tag = "",
                }
            else
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            end
        end
        if #events == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", header_line, header
            ), 0)
        end
        local branches = {}
        for index, name in ipairs(names) do
            branches[index] = {
                name = name,
                row = index - 1,
                start = starts[name],
                last = ends[name],
            }
        end
        return { branches = branches, events = events }
    end

    -- The longest id or tag an event carries.
    local function gitgraph_longest(plan)
        local longest = 1
        for _, event in ipairs(plan.events) do
            for _, text in ipairs({ event.id, event.tag }) do
                local span = core.cell_length(text)
                if span > longest then
                    longest = span
                end
            end
        end
        return longest
    end

    -- The column pitch the labels need at the budget `cut`: a dot's column, a
    -- blank, then the label the column carries.
    local function gitgraph_pitch(plan, cut)
        local pitch = 4
        for _, event in ipairs(plan.events) do
            for _, text in ipairs({ event.id, event.tag }) do
                local span = core.cell_length(core.label_cut(text, cut))
                if span + 3 > pitch then
                    pitch = span + 3
                end
            end
        end
        return pitch
    end

    -- The rail row of the branch named `name`: the middle row of its row block.
    local function gitgraph_rail_row(plan, name)
        for _, branch in ipairs(plan.branches) do
            if branch.name == name then
                return (branch.row * 4) + 1
            end
        end
        return -1
    end

    -- The branch a branch was opened from: the branch whose rail spans its start
    -- column one row above it, and `main` where none does.
    local function gitgraph_parent_of(plan, name)
        local held = nil
        for _, branch in ipairs(plan.branches) do
            if branch.name == name then
                held = branch
                break
            end
        end
        if held == nil then
            return "main"
        end
        local parent = "main"
        for _, branch in ipairs(plan.branches) do
            if branch.row < held.row
                and branch.start <= held.start
                and branch.last >= held.start
            then
                parent = branch.name
            end
        end
        return parent
    end

    -- The elbow one rail joins another by at column `x`: the joint on the row the
    -- run leaves, the vertical cells between, and the corner on the row it reaches
    -- (a dot the rail carries at that column stands in its place).
    local function gitgraph_elbow(grid, x, from_y, to_y, through)
        if from_y == to_y then
            return grid
        end
        local out = grid
        local down = to_y > from_y
        local joint
        if down then
            joint = "┐"
            if through then
                joint = "┬"
            end
        else
            joint = "┘"
            if through then
                joint = "┴"
            end
        end
        out = draw_mod.grid_put(out, x, from_y, joint)
        for row = math.min(from_y, to_y) + 1, math.max(from_y, to_y) - 1 do
            out = draw_mod.grid_put(out, x, row, "│")
        end
        if draw_mod.grid_at(out, x, to_y, "") == "─" then
            local corner = "┌"
            if down then
                corner = "└"
            end
            out = draw_mod.grid_put(out, x, to_y, corner)
        end
        return out
    end

    -- One card's lines at the label budget `cut`: a row block per branch (the label
    -- row, the rail row, the tag row, a blank), a column per event, the rail runs,
    -- the dots and the elbows a branch and a merge join their rails by.
    local function gitgraph_lines(plan, cut)
        local branches = plan.branches
        local events = plan.events
        local pitch = gitgraph_pitch(plan, cut)
        local total = math.max((#events - 1) * pitch + pitch, 1)
        local height = math.max((#branches - 1) * 4 + 3, 1)
        local grid = draw_mod.grid_new(height, total)
        for _, branch in ipairs(branches) do
            local y = (branch.row * 4) + 1
            for x = branch.start * pitch, branch.last * pitch do
                if x < total then
                    grid = draw_mod.grid_put(grid, x, y, "─")
                end
            end
        end
        for _, event in ipairs(events) do
            local x = event.col * pitch
            local y = gitgraph_rail_row(plan, event.branch)
            local room = pitch - 3
            local id = core.label_cut(event.id, room)
            local tag = core.label_cut(event.tag, room)
            if id ~= "" then
                grid = draw_mod.flow_text(grid, id, x + 2, y - 1, false, total)
            end
            if tag ~= "" then
                grid = draw_mod.flow_text(grid, tag, x + 2, y + 1, false, total)
            end
            grid = draw_mod.grid_put(grid, x, y, "●")
        end
        for index = 2, #branches do
            local branch = branches[index]
            local x = branch.start * pitch
            local y = (branch.row * 4) + 1
            local parent = gitgraph_parent_of(plan, branch.name)
            local through = false
            for _, one in ipairs(branches) do
                if one.name == parent and one.last > branch.start then
                    through = true
                end
            end
            grid = gitgraph_elbow(grid, x, gitgraph_rail_row(plan, parent), y, through)
        end
        for _, event in ipairs(events) do
            if event.kind == "merge" then
                local x = event.col * pitch
                local y = gitgraph_rail_row(plan, event.branch)
                local fy = gitgraph_rail_row(plan, event.from)
                grid = gitgraph_elbow(grid, x, fy, y, false)
            end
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
    local function gitgraph_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if core.cell_length(core.trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a gitgraph block: the label budget shrunk until the drawing fits
    -- the card, every line held to the width, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    local function render_gitgraph(content, width)
        local ok, plan = pcall(parse_gitgraph, content)
        if not ok then
            return core.fallback_card(content, width)
        end
        local cut = gitgraph_longest(plan)
        local lines = gitgraph_lines(plan, cut)
        while not gitgraph_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = gitgraph_lines(plan, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = ladder.flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_gitgraph, render_gitgraph
end)()

return {
    parse_gitgraph = parse_gitgraph,
    render_gitgraph = render_gitgraph,
}

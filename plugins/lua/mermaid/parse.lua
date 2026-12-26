-- The flowchart parse: `statements_of` and `parse_flowchart`.

local core = require("core")
local graph_mod = require("graph")
local containers_mod = require("containers")
local container_groups = require("container-groups")
local dialects = require("dialects")

-- ─── the flowchart parse ────────────────────────────────────────────────────

-- The statements of a block: one per line, each line split on `;`, trimmed, the
-- empty ones and the `%%` comment lines dropped. Each statement carries the
-- 1-based physical source line it was written on: a `;` writes two statements on
-- one line, so a reject names that line rather than the statement's index. A
-- leading frontmatter block is dropped first, and the lines it took still count.
local function statements_of(content)
    local body = core.strip_frontmatter(content)
    local dropped = #core.lines_of(content) - #core.lines_of(body)
    local out = {}
    for index, line in ipairs(core.lines_of(body)) do
        for _, part in ipairs(core.split_row(line, ";")) do
            local statement = core.trim(part)
            if statement ~= "" and statement:sub(1, 2) ~= "%%" then
                out[#out + 1] = { line = index + dropped, statement = statement }
            end
        end
    end
    return out
end

-- The graph a flowchart-family block declares: its direction, its nodes in
-- first-seen order, their labels, its edges, and (for a block carrying
-- containers) its nested container records. A block this renderer does not
-- accept throws, carrying the statement it rejected and that statement's number.
local function parse_flowchart(content)
    local statements = statements_of(content)
    if #statements == 0 then
        error("  line 1\n  why: empty source", 0)
    end
    local header = statements[1].statement
    local header_line = statements[1].line
    local words = core.split_row((header:gsub("%s+", " ")), " ")
    local family = words[1]
    local state = family == "stateDiagram" or family == "stateDiagram-v2"
    local usecase = family == "usecase"
    local architecture = family == "architecture" or family == "architecture-beta"
    local agentflow = family == "agentflow" or family == "agentflow-beta"
    local known = state
        or family == "graph"
        or family == "flowchart"
        or family == "swimlane"
        or usecase
        or architecture
        or agentflow
    if not known then
        error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
    end
    local written = "TB"
    if not state and not architecture and #words > 1 then
        written = words[2]:upper()
    end
    local dir = written
    if written == "TD" then
        dir = "TB"
    end
    if not core.holds(containers_mod.FLOW_DIRECTIONS, dir) then
        error(string.format(
            "  line %d: %s\n  why: unknown direction %s",
            header_line, header, written
        ), 0)
    end
    if architecture and #words > 1 then
        error(string.format(
            "  line %d: %s\n  why: unknown direction %s",
            header_line, header, words[2]:upper()
        ), 0)
    end
    local rest = {}
    for index = 2, #statements do
        rest[#rest + 1] = statements[index]
    end
    if usecase then
        rest = dialects.usecase_of(rest)
    elseif architecture then
        rest = dialects.architecture_of(rest, family)
    elseif agentflow then
        rest = dialects.agentflow_of(rest, family)
    end
    if state then
        -- A composite `state <id> { ... }` scope pairs its braces the way a
        -- container pairs its `end`, and its members draw through the same wall
        -- boxes: the tree reader, the id rules and the cluster pass are shared.
        local tree = containers_mod.flow_tree_of(true, rest)
        local owners = container_groups.flow_owners_of(true, tree)
        local built = container_groups.flow_group_of(true, family, dir, tree, false, "", owners, {}, header_line)
        if #built.nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no states declared",
                header_line, header
            ), 0)
        end
        return graph_mod.flow_noted({
            dir = dir,
            state = true,
            nodes = built.nodes,
            edges = built.edges,
            clusters = built.clusters,
        }, built.notes or {})
    end
    -- A container line opens a scope `end` closes; the tree reader nests them to
    -- any depth and rejects the block on any malformed pairing, an unknown
    -- `direction` argument, a `direction` line outside a container, a duplicate
    -- container id, or a container id that is also declared a member.
    local tree = containers_mod.flow_tree_of(false, rest)
    if #tree.children > 0 then
        local owners = container_groups.flow_owners_of(false, tree)
        local built = container_groups.flow_group_of(false, family, dir, tree, false, "", owners, {}, header_line)
        return {
            dir = dir,
            state = false,
            nodes = built.nodes,
            edges = built.edges,
            clusters = built.clusters,
        }
    end
    local plain = graph_mod.flow_graph_of(false, family, "", tree.own)
    if #plain.nodes == 0 then
        error(string.format("  line %d: %s\n  why: no nodes declared", header_line, header), 0)
    end
    local labelled = graph_mod.flow_labelled(false, plain.nodes, plain.named, plain.shaped, plain.barred)
    return { dir = dir, state = false, nodes = labelled, edges = plain.edges }
end

return {
    statements_of = statements_of,
    parse_flowchart = parse_flowchart,
}

-- The rex adapter: the muxer verbs the team flows drive when the session runs in
-- Rex, and the failure contract behind them. The Lua twin of the `rex.nu` of
-- `plugins/nu/teams/`.
--
-- Lua reaches neither the environment nor a process: the binary runs through the
-- `exec` bridge, and the block Rex names the session in arrives from the muxer
-- resolution, which is where the environment is read.

local json = require("json")

-- What the child said, trimmed of the whitespace it ends on.
local function trimmed(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- One rex command, fail-fast: a non-zero exit raises one sentence carrying the
-- command, what the child said and the exit code. The child's message is its
-- stderr, the bridge's own field; a child that said nothing leaves the sentence
-- at the exit code.
local function rex_run(args)
    local answer = exec("rex", args)
    if answer.exit_code ~= 0 then
        local said = trimmed(answer.stderr)
        local sentence = "rex " .. table.concat(args, " ") .. " failed: "
        if said ~= "" then
            sentence = sentence .. said .. " "
        end
        error(sentence .. "exit " .. tostring(answer.exit_code), 0)
    end
    return answer.stdout
end

-- Closing is best-effort: the original failure is what the tool reports, so a
-- non-zero exit is swallowed and the child's stderr is dropped with it. The
-- acknowledgment is what the child printed.
local function rex_close(session, window_id)
    local answer = exec("rex", { "window", "close", "-s", session, window_id })
    if answer.exit_code ~= 0 then
        return nil
    end
    return answer.stdout
end

-- Closing one block is best-effort, on the window close's shape: a block already
-- gone is nothing to close, and the failure the flow reports is its own.
local function rex_close_block(session, block_id)
    local answer = exec("rex", { "block", "close", "-s", session, block_id })
    if answer.exit_code ~= 0 then
        return nil
    end
    return answer.stdout
end

-- The session this block belongs to: the `session: ` line of the block's own
-- inspection. The text form is deliberate: `block inspect --json` carries every
-- method and event schema (~100 KiB), which overruns the pipe.
local function rex_session(block)
    local answer = exec("rex", { "block", "inspect", block })
    if answer.exit_code ~= 0 then
        local said = trimmed(answer.stderr)
        local sentence = "rex block inspect failed: "
        if said ~= "" then
            sentence = sentence .. said .. " "
        end
        error(sentence .. "exit " .. tostring(answer.exit_code), 0)
    end
    for line in answer.stdout:gmatch("[^\n]+") do
        if line:sub(1, 8) == "session:" then
            return (line:gsub("session: ", "", 1))
        end
    end
    error("rex block inspect answered no session line", 0)
end

-- ─── layout ────────────────────────────────────────────────────────────────

-- The window a block sits in: the `window: ` line of the block's own inspection.
local function rex_window_of(session, block)
    local block_text = rex_run({ "block", "inspect", "-s", session, block })
    for line in block_text:gmatch("[^\n]+") do
        if line:sub(1, 7) == "window:" then
            return (line:gsub("window: ", "", 1))
        end
    end
    error("rex block inspect answered no window line", 0)
end

-- The layout tree a pane sits in: the layer of the window's inspection that holds
-- the pane's block.
local function rex_layout(session, pane_id)
    local info = json.decode(rex_run({
        "window",
        "inspect",
        "-s",
        session,
        rex_window_of(session, pane_id),
        "--json",
    }))
    for _, layer in ipairs(info.layers) do
        for _, block in ipairs(layer.blocks) do
            if block.block_id == pane_id then
                return layer.layout
            end
        end
    end
    error("pane " .. pane_id .. " is missing from the layout", 0)
end

-- Every block a layout node holds, in layout order: its own when it is a block,
-- else both sides'.
local function layout_blocks(node, into)
    if node.block_id ~= nil then
        into[#into + 1] = node.block_id
    else
        layout_blocks(node.split.before, into)
        layout_blocks(node.split.after, into)
    end
    return into
end

-- The block a layout node holds at its left edge.
local function layout_first(node)
    if node.block_id ~= nil then
        return node.block_id
    end
    return layout_first(node.split.before)
end

-- The block a layout node holds at its right edge.
local function layout_last(node)
    if node.block_id ~= nil then
        return node.block_id
    end
    return layout_last(node.split.after)
end

-- Whether `blocks` names `pane_id`.
local function holds(blocks, pane_id)
    for _, block in ipairs(blocks) do
        if block == pane_id then
            return true
        end
    end
    return false
end

-- One split's share of the space: `session.resize_pane` moves the border the pair
-- of blocks picks, so the left part's right edge and the right part's left edge
-- name it. Its `ratio` is the share the BEFORE part gets — the opposite side
-- from the `rex split --ratio` that made the split, which names the new block's
-- share — so the target is the before part's share of the blocks.
local function balance_split(session, split)
    local before = #layout_blocks(split.before, {})
    local target = before / (before + #layout_blocks(split.after, {}))
    if math.abs(target - split.ratio) < 0.001 then
        return
    end
    rex_run({
        "api",
        "call",
        "-s",
        session,
        "session.resize_pane",
        json.encode({
            after_block_id = layout_first(split.after),
            before_block_id = layout_last(split.before),
            direction = split.direction,
            ratio = target,
        }),
    })
end

-- Even out every split of a layout tree, so every block ends up the same size.
local function balance_node(session, node)
    if node.block_id ~= nil then
        return
    end
    balance_node(session, node.split.before)
    balance_node(session, node.split.after)
    balance_split(session, node.split)
end

-- ─── port ───────────────────────────────────────────────────────────────────

local rex = {}

-- The rex port: the muxer verbs the flows drive, scoped to this block's session,
-- and the pane key the state file is named after. `window new` starts the labeled
-- window and member 1's shell; members 2..N ride their splits, which rex executes
-- directly as a program (not shell source), so a leading `^` is dropped from their
-- command; member 1's command is written into its shell instead, where `^agent` is
-- the external escape. The add surface places one more daemon: `split_member`
-- splits the chain's last block, `run_member` writes the daemon into it, `rebalance`
-- restores equal widths, and `close_member` (best-effort) takes the block back out
-- when the add cannot finish.
function rex.port(block)
    local session = rex_session(block)
    local port = { pane = "rex:" .. block }

    -- `window new`: the workspace record the flows hold.
    function port.create(label, cwd)
        local created = json.decode(rex_run({
            "window",
            "new",
            "-s",
            session,
            label,
            "--focus=false",
            "-c",
            cwd,
            "--json",
        }))
        return {
            tab_id = created.window_id,
            workspace_id = session,
            root_pane = created.block_ids[1],
        }
    end

    -- `mount`: one split per member from the second on, each ratio the equal
    -- share the members left still need, then member 1's command written into the
    -- root block's shell. `rex split --ratio PCT` gives the new block — the after
    -- side — PCT percent of the split, so the share the members left still need is
    -- the ratio the split takes. The panes answer in the members' order.
    function port.mount(root_pane, members, cwd)
        local count = #members
        local splits = {}
        for index = 2, count do
            local pct = math.floor(100 / (count - index + 2))
            local args = members[index].args
            local command = {}
            if args[1]:sub(1, 1) == "^" then
                command[1] = args[1]:sub(2)
                for at = 2, #args do
                    command[at] = args[at]
                end
            else
                command = args
            end
            local words = {
                "split",
                "-s",
                session,
                "-b",
                root_pane,
                "--split",
                "right",
                "--ratio",
                tostring(pct),
                "--focus=false",
                "-c",
                cwd,
                "--json",
                "--",
            }
            for _, word in ipairs(command) do
                words[#words + 1] = word
            end
            local split = json.decode(rex_run(words))
            splits[#splits + 1] = split.block_ids[1]
        end
        -- The blocks in member order: the root, then the splits from the last one
        -- made back, as the nu twin reads them.
        local blocks = { root_pane }
        for index = #splits, 1, -1 do
            blocks[#blocks + 1] = splits[index]
        end
        local panes = {}
        for index, member in ipairs(members) do
            panes[index] = { pane_id = blocks[index], member = member.member }
        end
        local root_command = table.concat(members[1].args, " ") .. "\n"
        rex_run({
            "block",
            "call",
            "-s",
            session,
            "-b",
            root_pane,
            "write",
            json.encode({ data = root_command }),
        })
        return panes
    end

    -- `verify`: the root block names the window, and the window's label and block
    -- count must match the team the flow meant to mount.
    function port.verify(label, panes, roster)
        local root_block = panes[1].pane_id
        local window_id = rex_window_of(session, root_block)
        local info = json.decode(rex_run({
            "window",
            "inspect",
            "-s",
            session,
            window_id,
            "--json",
        }))
        local blocks = 0
        for _, layer in ipairs(info.layers) do
            blocks = blocks + #layer.blocks
        end
        local count = #roster
        if info.label ~= label or blocks ~= count then
            error(
                "rex window "
                    .. window_id
                    .. " shows "
                    .. tostring(blocks)
                    .. " blocks labelled "
                    .. tostring(info.label)
                    .. "; expected "
                    .. tostring(count)
                    .. " under "
                    .. label,
                0
            )
        end
    end

    -- `close`: the window goes away for good.
    function port.close(workspace_id)
        rex_close(session, workspace_id)
    end

    -- `abandon`: the tear-down hands its acknowledgment back, unused.
    function port.abandon(workspace_id)
        return rex_close(session, workspace_id)
    end

    -- `split_member`: one more plain shell beside the anchor block. The ratio is a
    -- starting point only — it names the new block's own share, and `rebalance`
    -- corrects every off split once the block exists.
    function port.split_member(anchor_pane, cwd)
        local split = json.decode(rex_run({
            "split",
            "-s",
            session,
            "-b",
            anchor_pane,
            "--split",
            "right",
            "--ratio",
            "50",
            "--focus=false",
            "-c",
            cwd,
            "--json",
        }))
        return split.block_ids[1]
    end

    -- `run_member`: the member's daemon written into its own shell, the way `mount`
    -- writes member 1's.
    function port.run_member(pane_id, args)
        local command = table.concat(args or {}, " ") .. "\n"
        return rex_run({
            "block",
            "call",
            "-s",
            session,
            "-b",
            pane_id,
            "write",
            json.encode({ data = command }),
        })
    end

    -- `rebalance`: every pane must be one of the window's blocks, then every split
    -- gives each side its share of the blocks.
    function port.rebalance(panes)
        local layout = rex_layout(session, panes[1].pane_id)
        local held = layout_blocks(layout, {})
        for _, pane in ipairs(panes) do
            if not holds(held, pane.pane_id) then
                error("pane " .. pane.pane_id .. " is missing from the layout", 0)
            end
        end
        balance_node(session, layout)
    end

    -- `close_member`: the block goes back out when the add cannot finish.
    function port.close_member(pane_id)
        rex_close_block(session, pane_id)
    end

    return port
end

return rex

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

-- ─── port ───────────────────────────────────────────────────────────────────

local rex = {}

-- The member verbs the rex port does not carry: adding and removing a member
-- drive the split, resize and close verbs only the herdr port has.
local function herdr_only(sentence)
    return function()
        error(sentence, 0)
    end
end

-- The rex port: the muxer verbs the flows drive, scoped to this block's session,
-- and the pane key the state file is named after. `window new` starts the labeled
-- window and member 1's shell; members 2..N ride their splits, which rex executes
-- directly as a program (not shell source), so a leading `^` is dropped from their
-- command; member 1's command is written into its shell instead, where `^agent` is
-- the external escape. Each member verb answers its refusal instead.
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
    -- root block's shell. The panes answer in the members' order.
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
        local block_text = rex_run({ "block", "inspect", "-s", session, root_block })
        local window_id = nil
        for line in block_text:gmatch("[^\n]+") do
            if line:sub(1, 7) == "window:" then
                window_id = (line:gsub("window: ", "", 1))
                break
            end
        end
        if window_id == nil then
            error("rex block inspect answered no window line", 0)
        end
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

    port.split_member = herdr_only("adding a member needs the herdr multiplexer")
    port.run_member = herdr_only("adding a member needs the herdr multiplexer")
    port.rebalance = herdr_only("removing a member needs the herdr multiplexer")
    port.close_member = herdr_only("removing a member needs the herdr multiplexer")

    return port
end

return rex

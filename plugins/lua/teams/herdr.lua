-- The herdr adapter: the multiplexer verbs the team flows drive, and the failure
-- contract behind them. The Lua twin of the `herdr.nu` of `plugins/nu/teams/`.
--
-- Lua reaches neither the environment nor a process, so the binary's resolution
-- and the run live in the sh script the `exec` bridge runs, which inherits the
-- process environment. The bridge hands the child's two streams back apart, so
-- no capture file is needed here.

local json = require("json")

-- The binary the environment names, else `herdr` on the path; the arguments are
-- the words the bridge already quoted, the first of them `$1`.
local RUN = [[
bin="${HERDR_BIN_PATH:-herdr}"
exec "$bin" "$@"
]]

-- The ANSI escape forms the capture text drops: one escape, one bracket, the
-- parameters and intermediates, and one final byte. An accepted approximation of
-- the nu `ansi strip` the twin reads the capture with.
local CSI = "\27%[[0-9;?]*[ -/]*[@-~]"

-- ─── run ────────────────────────────────────────────────────────────────────

-- What the child said, as one ANSI-free line of display material: the two
-- streams joined, trimmed line by line, the empty lines dropped. It names the
-- failing call's own words and nothing more; no verb routes on it.
local function capture_text(stderr, stdout)
    local clean = (stderr .. "\n" .. stdout):gsub(CSI, "")
    local lines = {}
    for line in (clean .. "\n"):gmatch("([^\n]*)\n") do
        local trimmed = line:gsub("^%s+", ""):gsub("%s+$", "")
        if trimmed ~= "" then
            lines[#lines + 1] = trimmed
        end
    end
    return table.concat(lines, " ")
end

-- A number as the nu twin writes it into a command line: an integer as itself, a
-- float in the shortest form that reads back to the same value, with a decimal
-- point when it carries no fraction — nu prints `1 / 2` as `0.5` and `40` as
-- `40.0`, where Lua's own tostring rounds to 14 digits.
local function number_text(value)
    if math.type(value) == "integer" then
        return tostring(value)
    end
    local text = string.format("%.17g", value)
    for digits = 1, 17 do
        local candidate = string.format("%." .. digits .. "g", value)
        if tonumber(candidate) == value and not candidate:find("[eE]") then
            text = candidate
            break
        end
    end
    if not text:find("[%.eE]") then
        text = text .. ".0"
    end
    return text
end

-- One herdr command, fail-fast: a non-zero exit raises one sentence carrying the
-- command, the exit code and what the child said. The words the child wrote only
-- reach that sentence, never a return value.
local function herdr_run(args)
    local command = { "-c", RUN, "sh" }
    for _, value in ipairs(args) do
        command[#command + 1] = value
    end
    local answer = exec("sh", command)
    if answer.exit_code ~= 0 then
        local said = capture_text(answer.stderr, answer.stdout)
        local sentence = "herdr "
            .. table.concat(args, " ")
            .. " failed: exit "
            .. tostring(answer.exit_code)
        if said ~= "" then
            sentence = sentence .. ": " .. said
        end
        error(sentence, 0)
    end
    return answer.stdout
end

-- The close verbs are best-effort: the failure the flow reports is its own, so a
-- non-zero exit is swallowed and the child's stderr is dropped with it. The
-- acknowledgment is what the child printed.
local function herdr_close(verb, id)
    local answer = exec("sh", { "-c", RUN, "sh", verb, "close", id })
    if answer.exit_code ~= 0 then
        return nil
    end
    return answer.stdout
end

-- ─── port ───────────────────────────────────────────────────────────────────

-- The pane key the state file is named after: the herdr session and the pane in
-- it, read where the environment is. A session that names no `HERDR_SESSION` has
-- no key to name its state file by, so the child exits non-zero and the port
-- refuses.
local PANE = [[
[ -n "$HERDR_SESSION" ] || exit 1
printf '%s:%s\n' "$HERDR_SESSION" "$HERDR_PANE_ID"
]]

-- The pane key of this session: `$HERDR_SESSION:$HERDR_PANE_ID`.
local function pane_key()
    local answer = exec("sh", { "-c", PANE, "sh" })
    if answer.exit_code ~= 0 then
        error("the herdr pane state needs HERDR_SESSION", 0)
    end
    return (answer.stdout:gsub("%s+$", ""))
end

-- The workspace the calling pane runs in: the tab lands there, whatever the UI
-- focus sits on. A pane that names no `HERDR_WORKSPACE_ID` has no workspace to
-- aim the tab at, so the child exits non-zero and `create` refuses before it
-- calls herdr.
local WORKSPACE = [[
[ -n "$HERDR_WORKSPACE_ID" ] || exit 1
printf '%s\n' "$HERDR_WORKSPACE_ID"
]]

-- The workspace of this session: the value `$HERDR_WORKSPACE_ID` holds.
local function workspace_id()
    local answer = exec("sh", { "-c", WORKSPACE, "sh" })
    if answer.exit_code ~= 0 then
        error("the herdr pane state needs HERDR_WORKSPACE_ID", 0)
    end
    return (answer.stdout:gsub("%s+$", ""))
end

-- The herdr verbs: the muxer verbs the flows drive. `create` starts the
-- workspace, `mount` fills it, `verify` checks the layout, `close` (best-effort)
-- closes it for good, `abandon` tears it down best-effort. The add surface places
-- one more daemon: `split_member` splits the chain's last pane, `run_member` runs
-- the daemon in it, `rebalance` restores equal widths, and `close_member`
-- (best-effort) takes the pane back out when the add cannot finish.
local herdr = {}

-- `tab create`: the workspace record the flows hold. The tab lands in the
-- workspace the calling pane runs in, never in the one the UI focus sits on.
function herdr.create(label, cwd)
    local created = json.decode(
        herdr_run({
            "tab",
            "create",
            "--workspace",
            workspace_id(),
            "--label",
            label,
            "--cwd",
            cwd,
            "--no-focus",
        })
    )
    return {
        tab_id = created.result.tab.tab_id,
        workspace_id = created.result.tab.workspace_id,
        root_pane = created.result.root_pane.pane_id,
    }
end

-- `mount`: split the workspace count-1 times from the right edge, each split
-- keeping its share of the room that is left, then run each member's daemon in
-- its own pane. The panes answer in the members' order.
function herdr.mount(root_pane, members, cwd)
    local count = #members
    local right = root_pane
    local pane_ids = { root_pane }
    for step = 1, count - 1 do
        local ratio = 1 / (count - step + 1)
        local split = json.decode(herdr_run({
            "pane",
            "split",
            right,
            "--direction",
            "right",
            "--ratio",
            number_text(ratio),
            "--cwd",
            cwd,
        }))
        right = split.result.pane.pane_id
        pane_ids[#pane_ids + 1] = right
    end
    local mounted = {}
    for index, member in ipairs(members) do
        mounted[index] = { pane_id = pane_ids[index], member = member.member }
    end
    for index, member in ipairs(members) do
        herdr.run_member(pane_ids[index], member.args)
    end
    return mounted
end

-- `verify`: every pane's width sits within 1 of the equal share of the area, or
-- the raise names the panes that do not — the panes the layout does not hold at
-- all among them.
function herdr.verify(label, panes, roster)
    local root_pane = panes[1].pane_id
    local count = #roster
    local layout = json.decode(herdr_run({ "pane", "layout", "--pane", root_pane }))
    local area_width = layout.result.layout.area.width
    local target = area_width / count
    local widths = {}
    for _, pane in ipairs(layout.result.layout.panes) do
        widths[pane.pane_id] = pane.rect.width
    end
    local failures = {}
    for _, pane in ipairs(panes) do
        local width = widths[pane.pane_id]
        if width == nil then
            failures[#failures + 1] = { pane_id = pane.pane_id, width = "missing" }
        elseif math.abs(width - target) > 1 then
            failures[#failures + 1] = { pane_id = pane.pane_id, width = number_text(width) }
        end
    end
    if #failures > 0 then
        error(
            "pane widths are unequal: "
                .. json.encode(failures)
                .. "; area width "
                .. number_text(area_width)
                .. ", target "
                .. number_text(target),
            0
        )
    end
end

-- `split_member`: one more pane beside the chain's last one. The ratio is a
-- starting point only — `rebalance` corrects every off split once the pane
-- exists.
function herdr.split_member(anchor_pane, cwd)
    local split = json.decode(herdr_run({
        "pane",
        "split",
        anchor_pane,
        "--direction",
        "right",
        "--ratio",
        "0.5",
        "--no-focus",
        "--cwd",
        cwd,
    }))
    return split.result.pane.pane_id
end

-- `run_member`: the member's daemon in its own pane.
function herdr.run_member(pane_id, args)
    local command = { "pane", "run", pane_id }
    for _, value in ipairs(args or {}) do
        command[#command + 1] = value
    end
    return herdr_run(command)
end

-- `rebalance`: equal widths need `1 / (count - index)` at every split. `--pane`
-- picks the split beside the pane it names, on the side the direction points at,
-- so a shrinking split is driven from its RIGHT member (direction left) and a
-- growing split from its LEFT member (direction right); naming the other side
-- would move a neighbouring split.
function herdr.rebalance(panes)
    local count = #panes
    local layout = json.decode(herdr_run({ "pane", "layout", "--pane", panes[1].pane_id }))
    local cells = {}
    for _, pane in ipairs(layout.result.layout.panes) do
        cells[pane.pane_id] = { x = pane.rect.x, y = pane.rect.y }
    end
    local splits = layout.result.layout.splits or {}
    for index, pane in ipairs(panes) do
        local cell = cells[pane.pane_id]
        if cell == nil then
            error("pane " .. pane.pane_id .. " is missing from the layout", 0)
        end
        local split = nil
        for _, candidate in ipairs(splits) do
            if candidate.rect.x == cell.x and candidate.rect.y == cell.y then
                split = candidate
                break
            end
        end
        if split ~= nil then
            local delta = (1 / (count - (index - 1))) - split.ratio
            if math.abs(delta) >= 0.001 then
                if delta > 0 then
                    herdr_run({
                        "pane",
                        "resize",
                        "--direction",
                        "right",
                        "--amount",
                        number_text(delta),
                        "--pane",
                        pane.pane_id,
                    })
                else
                    herdr_run({
                        "pane",
                        "resize",
                        "--direction",
                        "left",
                        "--amount",
                        number_text(math.abs(delta)),
                        "--pane",
                        panes[index + 1].pane_id,
                    })
                end
            end
        end
    end
end

-- `close_member`: the pane goes back out when the add cannot finish.
function herdr.close_member(pane_id)
    herdr_close("pane", pane_id)
end

-- `close`: the workspace goes away for good.
function herdr.close(tab_id)
    herdr_close("tab", tab_id)
end

-- `abandon`: the tear-down hands its acknowledgment back, unused.
function herdr.abandon(tab_id)
    return herdr_close("tab", tab_id)
end

-- The herdr port: the verbs above, scoped to this session's pane. `pane` is the
-- key the state file is named after.
function herdr.port()
    return {
        pane = pane_key(),
        create = herdr.create,
        mount = herdr.mount,
        verify = herdr.verify,
        close = herdr.close,
        abandon = herdr.abandon,
        split_member = herdr.split_member,
        run_member = herdr.run_member,
        rebalance = herdr.rebalance,
        close_member = herdr.close_member,
    }
end

return herdr

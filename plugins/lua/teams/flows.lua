-- The four mutation flows the team tools delegate to: spawn, add, remove and
-- dismiss, over the muxer adapters and the readiness wait. The Lua twin of the
-- flows in the `team.nu` of `plugins/nu/teams/`.

local json = require("json")
local port = require("muxer").port
local readiness = require("readiness")
local state = require("state")
local team = require("team")

-- The session's working directory: the exec bridge runs in the engine's cwd, so the
-- child that prints it answers for the session.
local PWD = "pwd\n"

-- Removing one member's URL file from the agents tree, as a take-back.
local RM_FILE = "rm -f \"$1\"\n"

-- The workspace the calling pane runs in, as the spawn checks the answer of
-- `port.create` against it. A session in rex sets no `HERDR_WORKSPACE_ID`, so the
-- child answers the empty string and the check is skipped there.
local HERDR_WORKSPACE = "printf '%s' \"$HERDR_WORKSPACE_ID\"\n"

-- What the child printed, trimmed of the whitespace it ends on.
local function trimmed(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- The session's working directory, as the port is handed it.
local function session_cwd()
    local answer = exec("sh", { "-c", PWD, "sh" })
    if answer.exit_code ~= 0 then
        error("the session working directory could not be resolved: " .. trimmed(answer.stderr), 0)
    end
    return trimmed(answer.stdout)
end

-- The timestamp a team record carries: local time with the utc offset written as
-- `:HH:MM` after the date — the shape nu's `%Y-%m-%dT%H:%M:%S%:z` writes. The `%:z`
-- form is not portable across C libraries, so the offset is built from the local and
-- the utc breakdown of the same instant.
local function started_at(now)
    local local_time = os.date("*t", now)
    local offset = now - os.time(os.date("!*t", now))
    local sign = "+"
    if offset < 0 then
        sign = "-"
        offset = -offset
    end
    return string.format(
        "%04d-%02d-%02dT%02d:%02d:%02d%s%02d:%02d",
        local_time.year,
        local_time.month,
        local_time.day,
        local_time.hour,
        local_time.min,
        local_time.sec,
        sign,
        math.floor(offset / 3600),
        math.floor((offset % 3600) / 60)
    )
end

-- Remove one member's URL file, best-effort: the flow has already failed, and its
-- own failure is what the tool reports.
local function remove_url_file(name)
    exec("sh", { "-c", RM_FILE, "sh", readiness.agents_root() .. "/" .. name .. ".url" })
end

-- The personas a spawn asked for: the caller's list, or the default list when the
-- call named none. The host hands an absent argument over as the null sentinel,
-- never as nil, so the check is on the type the argument must have.
local function requested_personas(personas)
    if type(personas) ~= "table" then
        return team.DEFAULT_PERSONAS
    end
    return personas
end

-- Whether `persona` is one of the slugs the session can spawn.
local function is_available(persona, available)
    for _, slug in ipairs(available) do
        if slug == persona then
            return true
        end
    end
    return false
end

-- The personas `available` names in a refusal: the slugs joined, or `none` when the
-- session has none.
local function named_personas(available)
    if #available == 0 then
        return "none"
    end
    return table.concat(available, ", ")
end

-- The team record the flows answer, without the timestamp the state file keeps.
local function answer_of(record, panes, members)
    return {
        name = record.name,
        label = record.label,
        tab_id = record.tab_id,
        workspace_id = record.workspace_id,
        panes = panes,
        members = members,
    }
end

local flows = {}

-- The workspace the calling pane runs in, or the empty string when the session
-- names none.
local function pane_workspace()
    local answer = exec("sh", { "-c", HERDR_WORKSPACE, "sh" })
    return trimmed(answer.stdout)
end

-- A tab that landed in another workspace sits nowhere the caller can reach, so
-- the spawn drops it. A session that names no workspace (rex) is not checked: the
-- port answers a session name there.
local function check_workspace(workspace)
    local home = pane_workspace()
    if home ~= "" and tostring(workspace.workspace_id) ~= home then
        error(
            "the tab landed in workspace "
                .. tostring(workspace.workspace_id)
                .. ", not the pane's workspace "
                .. home,
            0
        )
    end
end

-- The spawn flow: authorize, derive the team name, settle the persona list, then
-- drive the muxer port and commit the team record. A failure once the workspace
-- exists abandons it and re-raises the failure the port reported.
function flows.spawn(label, personas)
    team.guard()
    local team_name = team.name_from_label(label)
    local requested = requested_personas(personas)
    local pane = state.read()
    if pane.team ~= json.null then
        error("a team is active; run /team dismiss first", 0)
    end
    if #requested == 0 then
        error("no members requested", 0)
    end
    local available = team.available_personas()
    local unknown = {}
    for _, persona in ipairs(requested) do
        if not is_available(persona, available) then
            unknown[#unknown + 1] = persona
        end
    end
    if #unknown > 0 then
        error(
            "unknown persona: "
                .. table.concat(unknown, ", ")
                .. "; available personas: "
                .. named_personas(available),
            0
        )
    end
    local roster = {}
    local members = {}
    for _, persona in ipairs(requested) do
        local key = team.member_key(persona, roster)
        roster[#roster + 1] = key
        members[#members + 1] = { persona = persona, name = team_name .. "-" .. key }
    end
    local launches = {}
    for _, member in ipairs(members) do
        launches[#launches + 1] = {
            member = member.name,
            args = { "^agent", "a2a", "--agent", member.persona, "--name", member.name },
        }
    end
    local cwd = session_cwd()
    local workspace = port.create(label, cwd)
    local ok, outcome = pcall(function()
        check_workspace(workspace)
        local panes = port.mount(workspace.root_pane, launches, cwd)
        port.verify(label, panes, roster)
        readiness.wait(team_name, roster)
        return panes
    end)
    if not ok then
        port.abandon(workspace.tab_id)
        error(outcome, 0)
    end
    local record = {
        name = team_name,
        label = label,
        tab_id = workspace.tab_id,
        workspace_id = workspace.workspace_id,
        panes = outcome,
        members = members,
        started_at = started_at(os.time()),
    }
    local written = state.read()
    written.team = record
    state.write(written)
    return answer_of(record, outcome, members)
end

-- The add flow: authorize, derive the new member's key from the team record, split
-- the chain's last pane, run the daemon, rebalance, verify, wait for the one new
-- card, then commit the record. A failure takes the new pane back and removes the
-- URL file it may have left.
function flows.add(persona)
    team.guard()
    local pane = state.read()
    local held = pane.team
    if held == json.null then
        error("no active team for this pane", 0)
    end
    local available = team.available_personas()
    if not is_available(persona, available) then
        error(
            "unknown persona: "
                .. tostring(persona)
                .. "; available personas: "
                .. named_personas(available),
            0
        )
    end
    local prefix = held.name .. "-"
    local keys = {}
    for _, member in ipairs(held.members) do
        keys[#keys + 1] = member.name:sub(#prefix + 1)
    end
    local key = team.member_key(persona, keys)
    local name = held.name .. "-" .. key
    local cwd = session_cwd()
    local args = { "^agent", "a2a", "--agent", persona, "--name", name }
    local new_pane = port.split_member(held.panes[#held.panes].pane_id, cwd)
    local ok, outcome = pcall(function()
        port.run_member(new_pane, args)
        local panes = {}
        for _, present in ipairs(held.panes) do
            panes[#panes + 1] = present
        end
        panes[#panes + 1] = { pane_id = new_pane, member = name }
        port.rebalance(panes)
        local roster = {}
        for _, present in ipairs(keys) do
            roster[#roster + 1] = present
        end
        roster[#roster + 1] = key
        port.verify(held.label, panes, roster)
        readiness.wait(held.name, { key })
        return panes
    end)
    if not ok then
        port.close_member(new_pane)
        remove_url_file(name)
        error(outcome, 0)
    end
    local panes = outcome
    local members = {}
    for _, present in ipairs(held.members) do
        members[#members + 1] = present
    end
    members[#members + 1] = { persona = persona, name = name }
    local record = {}
    for field, value in pairs(held) do
        record[field] = value
    end
    record.panes = panes
    record.members = members
    local written = state.read()
    written.team = record
    state.write(written)
    return answer_of(record, panes, members)
end

-- The remove flow: authorize, resolve the member by name from the record, close its
-- pane best-effort, prune its URL file, rebalance the survivors and commit the
-- record without the member.
function flows.remove(member)
    team.guard()
    local pane = state.read()
    local held = pane.team
    if held == json.null then
        error("no active team for this pane", 0)
    end
    local members = {}
    for _, present in ipairs(held.members) do
        if present.name ~= member then
            members[#members + 1] = present
        end
    end
    if #members == #held.members then
        local named = {}
        for _, present in ipairs(held.members) do
            named[#named + 1] = present.name
        end
        error(
            "unknown member: " .. tostring(member) .. "; members: " .. table.concat(named, ", "),
            0
        )
    end
    if #members == 0 then
        error("the last member cannot be removed; use /team dismiss", 0)
    end
    local panes = {}
    local closing = nil
    for _, present in ipairs(held.panes) do
        if present.member == member then
            closing = present
        else
            panes[#panes + 1] = present
        end
    end
    if closing ~= nil then
        port.close_member(closing.pane_id)
    end
    remove_url_file(member)
    port.rebalance(panes)
    local record = {}
    for field, value in pairs(held) do
        record[field] = value
    end
    record.panes = panes
    record.members = members
    local written = state.read()
    written.team = record
    state.write(written)
    return answer_of(record, panes, members)
end

-- The dismiss flow: authorize, close the workspace best-effort, then clear the
-- team record. The close is best-effort, so the state clear is the flow's only
-- remaining failure.
function flows.dismiss()
    team.guard()
    local pane = state.read()
    local held = pane.team
    if held == json.null then
        error("no active team for this pane", 0)
    end
    port.close(held.tab_id)
    state.clear_team()
    return held
end

return flows

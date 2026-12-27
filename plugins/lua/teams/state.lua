-- The pane state: one JSON record per pane, carrying the persona last seen and the
-- active team. The Lua twin of the `state.nu` of `plugins/nu/teams/`.
--
-- Lua reaches neither the environment nor the filesystem, so the cache root and
-- the write live in the sh scripts the `exec` bridge runs, which inherit the
-- process environment. The pane key the file is named after is the resolved
-- multiplexer port's.

local json = require("json")
local port = require("muxer").port

-- The cache root the state file hangs under, read where the environment is:
-- `NU_AGENT_CACHE_HOME` and the XDG ladder name a cache ROOT, never the
-- application directory. Unset, the ladder ends at `$HOME/.cache`.
local ROOT = [[
root="${NU_AGENT_CACHE_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}}"
printf '%s\n' "$root"
]]

-- The state read: a pane that has never written a state file answers nothing.
local STATE_READ = [[
[ -f "$1" ] || exit 0
cat "$1"
]]

-- The state write: the JSON text arrives as the last argument, lands in a `.tmp`
-- beside the file, and replaces the file in one rename; a failure leaves no
-- `.tmp` behind.
local STATE_WRITE = [[
path="$1"
text="$2"
tmp="$path.tmp"
mkdir -p "$(dirname "$path")" || exit 1
if printf '%s' "$text" > "$tmp" && mv -f "$tmp" "$path"; then
    exit 0
fi
rm -f "$tmp"
exit 1
]]

-- The state path, resolved at the first state use and kept for the rest of the
-- session: the engine holds one resident Lua state per plugin, so the answer
-- stands for the whole session. The nu twin resolves per call; the cached answer
-- is the ruling here.
local resolved = nil

-- Run `script` through the managed shell-out with `args` as its positional
-- arguments, and answer what it printed. A non-zero exit raises with the
-- script's own stderr sentence.
local function run_script(script, args)
    local command = { "-c", script, "sh" }
    for _, value in ipairs(args or {}) do
        command[#command + 1] = value
    end
    local answer = exec("sh", command)
    if answer.exit_code ~= 0 then
        error("teams state script failed: " .. tostring(answer.stderr), 0)
    end
    return answer.stdout
end

-- The resolved state path, from the cache ladder at the first use.
local function state_path()
    if resolved == nil then
        local root = run_script(ROOT):match("^([^\n]*)")
        if root == nil or root == "" then
            error("the state path could not be resolved", 0)
        end
        resolved = root .. "/nu-agent/teams/" .. port.pane .. ".json"
    end
    return resolved
end

-- One JSON state record: the persona last seen and the active team. Missing
-- fields read as the null token, so every record carries all three keys.
local function state_of(text)
    local state = json.decode(text)
    if type(state) ~= "table" then
        error("the state file does not hold a JSON record", 0)
    end
    if state.agent == nil then
        state.agent = json.null
    end
    if state.model == nil then
        state.model = json.null
    end
    if state.team == nil then
        state.team = json.null
    end
    return state
end

-- A context field as state carries it: the host hands an absent field over as the
-- null sentinel, never as Lua's nil, so the check is on the type the field must
-- have.
local function text_or_null(value)
    if type(value) == "string" then
        return value
    end
    return json.null
end

local state = {}

-- The pane's state: the empty record when no file exists.
function state.read()
    local text = run_script(STATE_READ, { state_path() })
    if text == "" then
        return { agent = json.null, model = json.null, team = json.null }
    end
    return state_of(text)
end

-- Write `record` as the pane's JSON state file and answer it.
function state.write(record)
    run_script(STATE_WRITE, { state_path(), json.encode(record) })
    return record
end

-- Clearing the team keeps the persona: the pane stays the same session.
function state.clear_team()
    local record = state.read()
    record.team = json.null
    return state.write(record)
end

-- The persona the lifecycle handlers last saw, written beside the team.
function state.record_persona(context)
    local record = state.read()
    record.agent = text_or_null(context.agent)
    record.model = text_or_null(context.model)
    return state.write(record)
end

return state

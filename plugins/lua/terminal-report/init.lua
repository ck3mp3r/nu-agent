-- Lifecycle signals to the surrounding multiplexer, for the two terminals this
-- repo configures: herdr's pane protocol, and Rex's Program Status Protocol
-- (OSC 7501). Each side returns when its marker variable is absent, so the
-- plugin is a no-op anywhere else. Failures are swallowed: a turn must never
-- depend on the terminal understanding the report.
--
-- The Lua twin of the `mod.nu` of `plugins/nu/terminal-report/`. Lua reaches no
-- environment, so the marker guards and the `/dev/tty` redirect live inside the
-- shell scripts the `exec` bridge runs.

plugin_manifest({
    name = "terminal-report",
    version = "0.1.0",
    capabilities = {
        "on_agent_started",
        "on_turn_started",
        "on_turn_completed",
        "on_agent_stopped",
        "on_permission_requested",
        "on_permission_decision_timed_out",
        "on_permission_decision_submitted",
        "on_permission_request_cancelled",
        "on_permission_auto_resolved",
        "on_permission_decision_ignored",
        "on_agent_switched",
    },
    tools = {},
})

local AGENT_ID = "nu-a"

-- ─── shared ───────────────────────────────────────────────────────────────

-- The host hands an absent context field over as the null sentinel, never as
-- Lua's nil, so the check is on the type the field must have.
local function agent_label(agent)
    if type(agent) ~= "string" then
        return AGENT_ID
    end
    return AGENT_ID .. ": " .. agent
end

-- The first `limit` characters of `text`, never cutting a character in half.
local function head(text, limit)
    if utf8.len(text) == nil then
        return text:sub(1, limit)
    end
    local offset = utf8.offset(text, limit + 1)
    if offset == nil then
        return text
    end
    return text:sub(1, offset - 1)
end

-- Free text is one line for both protocols: herdr prints it, OSC 7501 forbids
-- control characters outright and takes it base64'd.
local function flatten(text, limit)
    local collapsed = tostring(text):gsub("%s+", " ")
    local flat = collapsed:match("^%s*(.-)%s*$")
    return head(flat, limit)
end

-- OSC 7501 values exclude ':' and ';' and control characters.
local function sanitize(text, limit)
    local clean = tostring(text):gsub("[^A-Za-z0-9_.,+/=%-]+", "-")
    return head(clean, limit)
end

-- Standard base64 with padding: the form the Nushell `encode base64` answers.
local B64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"

local function symbol(value)
    return B64_ALPHABET:sub(value + 1, value + 1)
end

local function b64(text)
    local encoded = {}
    local index = 1
    while index <= #text do
        local first = text:byte(index)
        local second = text:byte(index + 1)
        local third = text:byte(index + 2)
        local triple = first * 65536 + (second or 0) * 256 + (third or 0)
        encoded[#encoded + 1] = symbol(math.floor(triple / 262144) % 64)
        encoded[#encoded + 1] = symbol(math.floor(triple / 4096) % 64)
        encoded[#encoded + 1] = second and symbol(math.floor(triple / 64) % 64) or "="
        encoded[#encoded + 1] = third and symbol(triple % 64) or "="
        index = index + 3
    end
    return table.concat(encoded)
end

-- herdr ignores any report whose seq is not higher than the last seq it
-- accepted from this source, across sessions and restarts. The nu twin emits
-- epoch nanoseconds (mod.nu:65): the wall term anchors the scale against
-- history; the CPU term breaks ties inside one wall second.
local function seq()
    return tostring(os.time() * 1000000000 + math.floor(os.clock() * 1000000) * 1000)
end

-- ─── herdr ──────────────────────────────────────────────────────────────────

local HERDR_SCRIPT = [[
[ -n "$HERDR_PANE_ID" ] || exit 0
bin="${HERDR_BIN_PATH:-herdr}"
if [ "$#" -ge 4 ]; then
    "$bin" pane report-agent "$HERDR_PANE_ID" --source nu-agent --agent "$1" --state "$2" --seq "$3" --message "$4"
else
    "$bin" pane report-agent "$HERDR_PANE_ID" --source nu-agent --agent "$1" --state "$2" --seq "$3"
fi
]]

local HERDR_RELEASE = [[
[ -n "$HERDR_PANE_ID" ] || exit 0
bin="${HERDR_BIN_PATH:-herdr}"
"$bin" pane release-agent "$HERDR_PANE_ID" --source nu-agent --agent "$1"
]]

local function herdr_report(state, message, agent)
    local args = { "-c", HERDR_SCRIPT, "sh", agent_label(agent), state, seq() }
    if message ~= nil then
        args[#args + 1] = flatten(message, 79)
    end
    pcall(exec, "sh", args)
end

local function herdr_release(agent)
    pcall(exec, "sh", { "-c", HERDR_RELEASE, "sh", agent_label(agent) })
end

-- ─── rex ───────────────────────────────────────────────────────────────────

-- The report belongs to the terminal the agent runs in. The plugin runner
-- captures the handler's stdout, so it is not usable there — but the controlling
-- terminal is: /dev/tty needs no probe, because a plugin that runs in a terminal
-- always has one.
local REX_SCRIPT = [[
[ -n "$REX_BLOCK" ] || exit 0
printf '\033]7501;%s\033\\' "$1" > /dev/tty
]]

-- Every report replaces its record, so app travels with each one.
local function rex_report(state, message, agent, kind)
    local app = agent
    if type(app) ~= "string" then
        app = AGENT_ID
    else
        app = sanitize(app, 32)
    end
    local pairs = { "state=" .. state, "app=" .. app }
    if kind ~= nil then
        pairs[#pairs + 1] = "kind=" .. sanitize(kind, 16)
    end
    if message ~= nil then
        pairs[#pairs + 1] = "msg=" .. b64(flatten(message, 200))
    end
    pcall(exec, "sh", { "-c", REX_SCRIPT, "sh", table.concat(pairs, ":") })
end

-- ─── events ────────────────────────────────────────────────────────────────

function on_agent_started(context)
    herdr_report("idle", nil, context.agent)
    rex_report("idle", nil, context.agent)
end

function on_turn_started(context)
    herdr_report("working", context.prompt, context.agent)
    rex_report("working", context.prompt, context.agent)
end

function on_turn_completed(context)
    -- herdr has no finished state; Rex distinguishes done from idle so the result
    -- stays visible in the session picker until looked at.
    herdr_report("idle", nil, context.agent)
    rex_report("done", "Finished this turn", context.agent)
end

function on_permission_requested(context)
    herdr_report("blocked", nil, context.agent)
    rex_report("blocked", context.prompt, context.agent, "permission")
end

function on_permission_decision_timed_out(context)
    herdr_report("working", nil, context.agent)
    rex_report("working", nil, context.agent)
end

function on_permission_decision_submitted(context)
    herdr_report("working", nil, context.agent)
    rex_report("working", nil, context.agent)
end

function on_permission_request_cancelled(context)
    herdr_report("idle", nil, context.agent)
    rex_report("idle", nil, context.agent)
end

function on_permission_auto_resolved(context)
    local payload = context.payload
    local action = nil
    if type(payload) == "table" then
        action = payload.action
    end
    if action == nil then
        action = "unknown"
    end
    herdr_report("working", nil, context.agent)
    rex_report("working", "Auto-resolved " .. tostring(action), context.agent)
end

function on_permission_decision_ignored(context)
    -- A stale or duplicate decision never changes the gate state; the helpers'
    -- marker guards make the no-op safe.
end

function on_agent_switched(context)
    herdr_report("idle", nil, context.agent)
    rex_report("idle", nil, context.agent)
end

function on_agent_stopped(context)
    herdr_release(context.agent)
    rex_report("clear", nil, context.agent)
end

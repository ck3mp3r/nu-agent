-- The readiness half of the team flows: the agents tree the member URL files
-- live in, and the roster-wide wait that polls every member's card until they all
-- answer. The Lua twin of the `team.nu` of `plugins/nu/teams/`.
--
-- Lua reaches neither the environment nor a network, so the cache ladder and the
-- poll live in the sh scripts the `exec` bridge runs, which inherit the process
-- environment. The wait never sleeps in Lua: one exec call carries the whole
-- loop, and the cancel flag kills its child group with it.

-- The card a running daemon serves: the path the discovery browser fetches.
local CARD_PATH = ".well-known/agent-card.json"

-- How long the roster gets to answer, and how often each member is asked. The
-- deadline is roster-wide: a roster that never comes up costs one wait, not one
-- wait per member.
local READINESS_DEADLINE = 30
local READINESS_INTERVAL = 0.5

-- The agents tree the URL files live under: the same cache ladder the state file
-- reads, with the `nu-agent/teams/agents` subtree joined on every leg.
local AGENTS_ROOT = [[
root="${NU_AGENT_CACHE_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}}"
printf '%s\n' "$root/nu-agent/teams/agents"
]]

-- The roster poll: the roster keys arrive as arguments after the team name, the
-- deadline and the interval. Every round reads each member's URL file again, asks
-- its card for an answer under a 2 s cap, and counts a member that answers no 200
-- as silent; a round that leaves nobody silent exits 0, and the deadline exits 1
-- with the silent keys, one per line.
local POLL = ([[
team="$1"
deadline="$2"
interval="$3"
shift 3
root="${NU_AGENT_CACHE_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}}/nu-agent/teams/agents"
card="]] .. CARD_PATH .. [["
end=$(( $(date +%s) + deadline ))
while :; do
    silent=""
    for key in "$@"; do
        base=""
        if [ -f "$root/$team-$key.url" ]; then
            base=$(tr -d '[:space:]' < "$root/$team-$key.url")
        fi
        code="000"
        if [ -n "$base" ]; then
            code=$(curl -s -o /dev/null -m 2 -w '%{http_code}' "$base/$card" 2>/dev/null)
        fi
        if [ "$code" != "200" ]; then
            silent="$silent$key
"
        fi
    done
    if [ -z "$silent" ]; then exit 0; fi
    if [ "$(date +%s)" -ge "$end" ]; then printf '%s' "$silent"; exit 1; fi
    sleep "$interval"
done
]])

-- What the child said, trimmed of the whitespace it ends on.
local function trimmed(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- The agents tree the URL files live in: the resolution runs in the child, which
-- reads the cache ladder Lua cannot.
local function agents_root()
    local answer = exec("sh", { "-c", AGENTS_ROOT, "sh" })
    if answer.exit_code ~= 0 then
        error("the agents root could not be resolved: " .. trimmed(answer.stderr), 0)
    end
    return trimmed(answer.stdout)
end

local readiness = {}

-- The agents tree the flows write, read and prune one member's URL file under.
readiness.agents_root = agents_root

-- The roster-wide wait: every member must answer before the team record commits.
-- Answers the empty silent set when every member came up, and raises the flows'
-- sentence naming the members that never did.
--
-- `deadline` and `interval` are the seconds the wait allows the roster as a whole
-- and the seconds between two rounds; the flows leave them out for the twin's own
-- 30 s and 500 ms.
function readiness.wait(team_name, roster, deadline, interval)
    local seconds = deadline or READINESS_DEADLINE
    local command = {
        "-c",
        POLL,
        "sh",
        team_name,
        tostring(seconds),
        tostring(interval or READINESS_INTERVAL),
    }
    for _, key in ipairs(roster) do
        command[#command + 1] = key
    end
    local answer = exec("sh", command)
    if answer.exit_code == 0 then
        return {}
    end
    if answer.exit_code ~= 1 then
        error(
            "the roster poll failed: exit "
                .. tostring(answer.exit_code)
                .. ": "
                .. trimmed(answer.stderr .. " " .. answer.stdout),
            0
        )
    end
    local silent = {}
    for key in answer.stdout:gmatch("[^\n]+") do
        silent[#silent + 1] = key
    end
    error(
        "no agent card answered for "
            .. table.concat(silent, ", ")
            .. " within "
            .. tostring(seconds)
            .. "sec",
        0
    )
end

return readiness

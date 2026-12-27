-- The multiplexer resolution: which port a flow drives, or the refusal. The Lua
-- twin of the `muxer.nu` of `plugins/nu/teams/`.
--
-- Lua reaches no environment, so the decision is made in the child the `exec`
-- bridge runs, which reads the environment Lua cannot. The port resolves once,
-- when this module is first required, and every module that drives it reads the
-- one answer.

local herdr = require("herdr")
local rex = require("rex")

-- Which multiplexer the session runs in: both herdr markers are set when the pane
-- runs inside herdr, and REX_BLOCK is set when it runs inside Rex. The Rex block
-- marker answers on the second line, which the rex port names the session by.
local MUXER_RESOLVE = [[
if [ -n "$HERDR_SOCKET_PATH" ] && [ -n "$HERDR_PANE_ID" ]; then
    printf 'herdr\n'
    exit 0
fi
if [ -n "$REX_BLOCK" ]; then
    printf 'rex\n%s\n' "$REX_BLOCK"
    exit 0
fi
printf 'none\n'
]]

-- What the resolver named: the kind on its first line and the Rex block marker on
-- its second.
local function resolved()
    local answer = exec("sh", { "-c", MUXER_RESOLVE, "sh" })
    if answer.exit_code ~= 0 then
        local said = (answer.stderr:gsub("^%s+", ""):gsub("%s+$", ""))
        error("the multiplexer could not be resolved: " .. said, 0)
    end
    return answer.stdout:match("^([^\n]*)\n?([^\n]*)")
end

-- The session's port: the herdr port, the rex port scoped to its block, or the
-- refusal of a session that runs in no multiplexer.
local function port_of()
    local kind, block = resolved()
    if kind == "herdr" then
        return herdr.port()
    end
    if kind == "rex" then
        return rex.port(block)
    end
    error("no supported multiplexer detected", 0)
end

local muxer = {}

-- The multiplexer port the flows drive, resolved once at load.
muxer.port = port_of()

return muxer

-- The multiplexer resolution: which port a flow drives, or the refusal. The Lua
-- twin of the `muxer.nu` of `plugins/nu/teams/`.
--
-- Lua reaches no environment, so the decision is made in the child the `exec`
-- bridge runs, which reads the environment Lua cannot; the port each marker selects
-- resolves its own values the same way.

local herdr = require("herdr")
local rex = require("rex")

-- Which multiplexer the session runs in: both herdr markers are set when the pane
-- runs inside herdr, and REX_BLOCK is set when it runs inside Rex.
local MUXER_RESOLVE = [[
if [ -n "$HERDR_SOCKET_PATH" ] && [ -n "$HERDR_PANE_ID" ]; then
    printf 'herdr\n'
    exit 0
fi
if [ -n "$REX_BLOCK" ]; then
    printf 'rex\n'
    exit 0
fi
printf 'none\n'
]]

-- Which multiplexer the add and remove flows can drive: both need the split,
-- resize and close verbs the herdr port carries and the rex port does not, so
-- REX_BLOCK selects nothing here.
local HERDR_RESOLVE = [[
if [ -n "$HERDR_SOCKET_PATH" ] && [ -n "$HERDR_PANE_ID" ]; then
    printf 'herdr\n'
    exit 0
fi
printf 'none\n'
]]

-- What the muxer resolver named: the kind alone, on its first line.
local function muxer_kind(script)
    local answer = exec("sh", { "-c", script, "sh" })
    if answer.exit_code ~= 0 then
        local said = (answer.stderr:gsub("^%s+", ""):gsub("%s+$", ""))
        error("the multiplexer could not be resolved: " .. said, 0)
    end
    return (answer.stdout:gsub("%s+$", ""))
end

local muxer = {}

-- The multiplexer port the spawn flow drives, or a refusal.
function muxer.spawn()
    local kind = muxer_kind(MUXER_RESOLVE)
    if kind == "herdr" then
        return herdr
    end
    if kind == "rex" then
        return rex.port()
    end
    error("no supported multiplexer detected", 0)
end

-- The multiplexer port the add flow drives, or a refusal.
function muxer.add()
    if muxer_kind(HERDR_RESOLVE) == "herdr" then
        return herdr
    end
    error("adding a member needs the herdr multiplexer", 0)
end

-- The multiplexer port the remove flow drives, or a refusal.
function muxer.remove()
    if muxer_kind(HERDR_RESOLVE) == "herdr" then
        return herdr
    end
    error("removing a member needs the herdr multiplexer", 0)
end

return muxer

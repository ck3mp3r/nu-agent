-- The team's own rules: the persona list a spawn launches, the name a label folds
-- to, the member key a persona becomes, and the guard every mutation stands
-- behind. The Lua twin of the `team.nu` and `guard.nu` of `plugins/nu/teams/`.

local state = require("state")

-- The longest team name the fold keeps: the mDNS hostname label has 63 bytes, and
-- a member name spends the rest on its persona and ordinal suffix.
local TEAM_NAME_MAX_CHARS = 40

local team = {}

-- The member personas a spawn launches when the caller names none, in pane order.
-- The orchestrator leads the team and is never a member.
team.DEFAULT_PERSONAS = { "developer", "researcher", "reviewer" }

-- The team name a label becomes: lowercase, every character outside [a-z0-9]
-- folded to a hyphen, hyphen runs collapsed, edge hyphens trimmed, then capped
-- from the end and trimmed again. A label that folds away is refused before any
-- multiplexer is touched.
--
-- The fold leaves ASCII alone, so the cap counts characters with the same bytes
-- `str substring` counts them with in the nu twin.
function team.name_from_label(label)
    local trimmed = label:lower():gsub("[^a-z0-9]", "-"):gsub("%-+", "-"):gsub("^%-+", ""):gsub("%-+$", "")
    if trimmed == "" then
        error("label has no name-legal characters: " .. label, 0)
    end
    return (trimmed:sub(1, TEAM_NAME_MAX_CHARS):gsub("^%-+", ""):gsub("%-+$", ""))
end

-- The key one member's persona becomes: the persona while no member holds it,
-- else the first free ordinal suffix — `developer-2`, `developer-3`... A member's
-- daemon name is the team name joined to this key, and its URL file is named after
-- the same key.
function team.member_key(persona, taken)
    local held = {}
    for _, key in ipairs(taken or {}) do
        held[key] = true
    end
    if not held[persona] then
        return persona
    end
    local ordinal = 2
    while held[persona .. "-" .. ordinal] do
        ordinal = ordinal + 1
    end
    return persona .. "-" .. ordinal
end

-- The persona slugs the session can spawn: the host reads them from the session's
-- persona directory, and answers them sorted.
function team.available_personas()
    return config.get("personas").personas
end

-- Whether the session carries an A2A transport. The setting's own name keys the
-- record the host answers, so the read is the bracketed one.
local function a2a_enabled()
    return config.get("a2a-enabled")["a2a-enabled"] == true
end

-- A team is led only from an orchestrator session that has an A2A transport.
function team.guard()
    local pane = state.read()
    if pane.agent ~= "orchestrator" then
        error("teams runs only in an orchestrator session", 0)
    end
    if not a2a_enabled() then
        error("this session has no A2A transport; start the orchestrator with the a2a subcommand", 0)
    end
end

return team

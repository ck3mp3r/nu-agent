-- The teams plugin: lead a team of agent personas, each in its own multiplexer
-- pane, and keep the active team in a pane-stated file. The Lua twin of the
-- `mod.nu` of `plugins/nu/teams/`: the same manifest, the same tools and the same
-- `/team` command.
--
-- Lua reaches neither the environment nor the filesystem: the sandbox refuses both.
-- The resolution ladder, the state file and every shell-out live in the sh scripts
-- the `exec` bridge runs, which inherit the process environment and start in the
-- session's working directory.

local json = require("json")

-- The four mutation flows the tools delegate to.
local flows = require("flows")

-- The pane state: the persona last seen and the active team.
local state = require("state")

-- The team's own rules: the persona list, the name fold, the guard.
local team = require("team")

plugin_manifest({
    name = "teams",
    version = "0.1.0",
    capabilities = {
        "on_agent_started",
        "on_agent_switched",
    },
    tools = {
        {
            name = "team_spawn",
            description = "Launch one pane per member persona for a team, in a new multiplexer tab.",
            parameters = {
                type = "object",
                properties = {
                    label = {
                        type = "string",
                        description = "A succinct summary of the objective, at most 24 characters.",
                        minLength = 1,
                        maxLength = 24,
                    },
                    personas = {
                        type = "array",
                        items = { type = "string" },
                        description = "The member personas to spawn, as slugs of the session's available personas. Omit to spawn the default list.",
                    },
                },
                required = { "label" },
            },
        },
        {
            name = "team_add_member",
            description = "Add one member persona to the active team, in a new pane.",
            parameters = {
                type = "object",
                properties = {
                    persona = {
                        type = "string",
                        description = "The persona slug the new member runs.",
                    },
                },
                required = { "persona" },
            },
        },
        {
            name = "team_remove_member",
            description = "Remove one member from the active team, closing its pane and rebalancing the rest.",
            parameters = {
                type = "object",
                properties = {
                    member = {
                        type = "string",
                        description = "The member name `/team status` reports for the member to remove.",
                    },
                },
                required = { "member" },
            },
        },
        {
            name = "team_dismiss",
            description = "Close the active team's panes and forget it.",
            parameters = { type = "object" },
        },
        {
            name = "team_status",
            description = "Report the active team, the default personas, and the available personas.",
            parameters = { type = "object" },
        },
    },
    commands = {
        {
            name = "team",
            description = "Lead a team, add or remove a member, then report or dismiss it.",
            instruction = [==[You lead a team. For `<objective>`: call team_spawn with label=a summary of the objective, 24 characters or fewer; when the user names the member personas (for example 'with two developers'), pass personas=[...] with the persona slugs verbatim, and when the user names none, omit it so the default list spawns. Then lead the team — check your agent-list tool until every member appears, decompose the objective, delegate subtasks with your A2A send tools, collect with A2A get, and synthesize the answer. For `add <persona>`: call team_add_member. For `remove <member-name>`: call team_remove_member. For `dismiss`: call team_dismiss. For a bare invocation: call team_status and report the active team, the default personas, and the available personas.]==],
            tools = {
                "team_spawn",
                "team_add_member",
                "team_remove_member",
                "team_dismiss",
                "team_status",
            },
        },
    },
})

-- ─── events ─────────────────────────────────────────────────────────────────

function on_agent_started(context)
    state.record_persona(context)
end

function on_agent_switched(context)
    state.record_persona(context)
end

-- ─── tools ──────────────────────────────────────────────────────────────────

-- The status answer: the active team, the persona list a bare spawn launches, and
-- the personas the session can spawn.
--
-- A pane with no team leaves `active` out: the host's answer face has no
-- script-side null — an empty table answers `[]` — and no team is not an empty
-- list.
function team_status()
    local pane = state.read()
    local answer = {
        ["default-personas"] = team.DEFAULT_PERSONAS,
        ["available-personas"] = team.available_personas(),
    }
    if pane.team ~= json.null then
        answer.active = pane.team
    end
    return answer
end

function team_spawn(label, personas)
    return flows.spawn(label, personas)
end

function team_add_member(persona)
    return flows.add(persona)
end

function team_remove_member(member)
    return flows.remove(member)
end

function team_dismiss()
    return flows.dismiss()
end

use guard.nu *
use muxer.nu *
use state.nu *
use team.nu *

# ─── port ──────────────────────────────────────────────────────────────────

# The composition root: the one place the multiplexer is resolved. The block runs
# once per load, so a session in no multiplexer — or a herdr pane with no session —
# fails the load, and every flow and the state key read the port it left behind.
export-env { $env.TEAMS_PORT = (teams_port) }

def plugin_manifest [] {
    {
        name: "teams"
        version: "0.1.0"
        capabilities: [
            "on_agent_started"
            "on_agent_switched"
        ]
        tools: [
            {
                name: "team_spawn"
                description: "Launch one pane per member persona for a team, in a new multiplexer tab."
                parameters: {
                    type: "object"
                    properties: {
                        label: {
                            type: "string"
                            description: "A succinct summary of the objective, at most 24 characters."
                            minLength: 1
                            maxLength: 24
                        }
                        personas: {
                            type: "array"
                            items: { type: "string" }
                            description: "The member personas to spawn, as slugs of the session's available personas. Omit to spawn the default list."
                        }
                    }
                    required: ["label"]
                }
            }
            {
                name: "team_add_member"
                description: "Add one member persona to the active team, in a new pane."
                parameters: {
                    type: "object"
                    properties: {
                        persona: {
                            type: "string"
                            description: "The persona slug the new member runs."
                        }
                    }
                    required: ["persona"]
                }
            }
            {
                name: "team_remove_member"
                description: "Remove one member from the active team, closing its pane and rebalancing the rest."
                parameters: {
                    type: "object"
                    properties: {
                        member: {
                            type: "string"
                            description: "The member name `/team status` reports for the member to remove."
                        }
                    }
                    required: ["member"]
                }
            }
            {
                name: "team_dismiss"
                description: "Close the active team's panes and forget it."
                parameters: { type: "object" }
            }
            {
                name: "team_status"
                description: "Report the active team, the default personas, and the available personas."
                parameters: { type: "object" }
            }
        ]
        commands: [
            {
                name: "team"
                description: "Lead a team, add or remove a member, then report or dismiss it."
                instruction: "You lead a team. For `<objective>`: call team_spawn with label=a summary of the objective, 24 characters or fewer; when the user names the member personas (for example 'with two developers'), pass personas=[...] with the persona slugs verbatim, and when the user names none, omit it so the default list spawns. Then lead the team — check your agent-list tool until every member appears, decompose the objective, delegate subtasks with your A2A send tools, collect with A2A get, and synthesize the answer. For `add <persona>`: call team_add_member. For `remove <member-name>`: call team_remove_member. For `dismiss`: call team_dismiss. For a bare invocation: call team_status and report the active team, the default personas, and the available personas."
                tools: ["team_spawn" "team_add_member" "team_remove_member" "team_dismiss" "team_status"]
            }
        ]
    }
}

# ─── events ────────────────────────────────────────────────────────────────

def on_agent_started [context] {
    teams_state_record_persona $context
}

def on_agent_switched [context] {
    teams_state_record_persona $context
}

# ─── tools ─────────────────────────────────────────────────────────────────

# spawn drives the muxer port through the domain flow; add, remove, dismiss and status do the same.

def team_spawn [label: string, personas?: list<string>] {
    team_spawn_flow $label $personas
}

def team_add_member [persona: string] {
    team_add_flow $persona
}

def team_remove_member [member: string] {
    team_remove_flow $member
}

def team_dismiss [] {
    team_dismiss_flow
}

def team_status [] {
    team_status_flow
}

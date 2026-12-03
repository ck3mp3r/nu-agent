use guard.nu *
use state.nu *
use team.nu *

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
                description: "Launch one pane per roster member for a team, in a new multiplexer tab."
                parameters: {
                    type: "object"
                    properties: {
                        team: {
                            type: "string"
                            description: "The roster to spawn. Defaults to build."
                            default: "build"
                        }
                        label: {
                            type: "string"
                            description: "A succinct summary of the objective, at most 24 characters."
                            minLength: 1
                            maxLength: 24
                        }
                    }
                    required: ["label"]
                }
            }
            {
                name: "team_dismiss"
                description: "Close the active team's panes and forget it."
                parameters: { type: "object" }
            }
            {
                name: "team_status"
                description: "Report the active team and the declared rosters."
                parameters: { type: "object" }
            }
        ]
        commands: [
            {
                name: "teams"
                description: "Spawn a team, lead it, then report or dismiss it."
                instruction: "You lead a team. For `build <objective>`: call team_spawn with team=build and label=a summary of the objective, 24 characters or fewer; then lead it — check your agent-list tool until every roster member appears, decompose the objective, delegate subtasks with your A2A send tools, collect with A2A get, and synthesize the answer. For `dismiss`: call team_dismiss. For a bare invocation: call team_status and report the active team and the declared rosters."
                tools: ["team_spawn" "team_dismiss" "team_status"]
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

# spawn drives the muxer port through the domain flow; dismiss and status do the same.

def team_spawn [label: string, team?: string] {
    team_spawn_flow $label ($team | default "build")
}

def team_dismiss [] {
    team_dismiss_flow
}

def team_status [] {
    team_status_flow
}

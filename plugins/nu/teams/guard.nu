use state.nu *

# ─── guard ─────────────────────────────────────────────────────────────────

# A team is led only from an orchestrator session that has an A2A transport.
export def team_guard [] {
    let state = (teams_state_read)
    if $state.agent? != "orchestrator" {
        error make { msg: "teams runs only in an orchestrator session" }
    }
    if not (agent-config a2a-enabled | get a2a-enabled) {
        error make { msg: "this session has no A2A transport; start the orchestrator with the a2a subcommand" }
    }
}

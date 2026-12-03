use guard.nu *
use muxer.nu *
use state.nu *

# ─── rosters ───────────────────────────────────────────────────────────────

# Named rosters, members in pane order. The orchestrator leads the team and is
# never a member.
const ROSTERS = {
    build: [developer researcher reviewer]
}

# The spawn-outcome commit: the team record written beside the persona, and the
# record the model receives (the tool delegates nothing).
def team_finish [name: string, label: string, tab_id: string, workspace_id: string, panes: list, members: list] {
    let team_record = {
        name: $name
        label: $label
        tab_id: $tab_id
        workspace_id: $workspace_id
        panes: $panes
        members: $members
        started_at: (date now | format date "%Y-%m-%dT%H:%M:%S%:z")
    }
    teams_state_write ((teams_state_read) | upsert team $team_record)
    {
        name: $name
        label: $label
        tab_id: $tab_id
        workspace_id: $workspace_id
        panes: $panes
        members: $members
    }
}

# ─── spawn ─────────────────────────────────────────────────────────────────

# The spawn flow: authorize, resolve the roster, drive the muxer port, commit the
# team record. The muxer is chosen once and never named again.
export def team_spawn_flow [label: string, team_name: string] {
    team_guard
    let port = (team_muxer)
    let state = (teams_state_read)
    if $state.team? != null {
        error make { msg: "a team is active; run /teams dismiss first" }
    }
    if not ($team_name in ($ROSTERS | columns)) {
        error make { msg: $"unknown team: ($team_name); declared rosters: ($ROSTERS | columns | str join ', ')" }
    }
    let roster = ($ROSTERS | get $team_name)
    let cwd = $env.PWD
    let workspace = (do $port.create $label $cwd)
    try {
        let members = ($roster | each {|member|
            {member: $member, args: ["^agent" "a2a" "--agent" $member "--name" $"($team_name)-($member)"]}
        })
        let panes = (do $port.mount $workspace.root_pane $members $cwd)
        do $port.verify $label $panes $roster
        team_finish $team_name $label $workspace.tab_id $workspace.workspace_id $panes $roster
    } catch {|failure|
        do $port.abandon $workspace.tab_id
        error make { msg: $failure.msg }
    }
}

# ─── dismiss ───────────────────────────────────────────────────────────────

# The dismiss flow: authorize, close the workspace through the port, then clear
# the team record. The close is fail-fast, so the state clears only once it worked.
export def team_dismiss_flow [] {
    team_guard
    let port = (team_muxer)
    let state = (teams_state_read)
    let team = ($state.team?)
    if $team == null {
        error make { msg: "no active team for this pane" }
    }
    do $port.close $team.tab_id
    teams_state_clear_team
    $team
}

# ─── status ────────────────────────────────────────────────────────────────

# The status flow: report the active team and the declared rosters. No guard:
# a bare /teams reports, it does not mutate.
export def team_status_flow [] {
    let state = (teams_state_read)
    {
        active: ($state.team?)
        rosters: ($ROSTERS | columns | each {|name| {name: $name, members: ($ROSTERS | get $name)}})
    }
}

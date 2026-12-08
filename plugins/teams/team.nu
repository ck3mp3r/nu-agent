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

# ─── readiness ─────────────────────────────────────────────────────────────

# How long the roster gets to answer, and how often each member is asked. The
# deadline is roster-wide: a roster that never comes up costs one wait, not one
# wait per member.
const READINESS_DEADLINE = 30sec
const READINESS_INTERVAL = 500ms

# The card a running daemon serves: the path the discovery browser fetches.
const CARD_PATH = ".well-known/agent-card.json"

# The cache root the member URL files live under. Same ladder as the state file
# (state.nu): the override, else the XDG cache base, then the plain `nu-agent`
# application directory and the plugin's own subtree.
def team_agents_root [] {
    let root = (($env.NU_AGENT_CACHE_HOME? | default ($env.XDG_CACHE_HOME? | default ($env.HOME | path join ".cache"))) | path join "nu-agent")
    $root | path join "teams" | path join "agents"
}

# Whether one member's card answers right now. The URL file is read again on
# every call, so a previous generation's dead address is never treated as final.
# The answer is the only input: 200 means ready, and a missing file, a dead
# address or any other status means keep waiting.
def team_member_ready [team_name: string, member: string] {
    let path = ((team_agents_root) | path join $"($team_name)-($member).url")
    if not ($path | path exists) {
        return false
    }
    let base = (try { open --raw $path | str trim } catch { "" })
    if $base == "" {
        return false
    }
    try {
        let answer = (http get --full --allow-errors --max-time 2sec $"($base)/($CARD_PATH)")
        ($answer | get status) == 200
    } catch {
        false
    }
}

# The roster-wide wait: every member must answer before the team record commits.
# Answers the members that never did, empty when all of them came up.
def team_await_roster [team_name: string, roster: list] {
    let deadline = ((date now) + $READINESS_DEADLINE)
    loop {
        let silent = ($roster | where {|member| not (team_member_ready $team_name $member)})
        if ($silent | is-empty) {
            return []
        }
        if (date now) > $deadline {
            return $silent
        }
        sleep $READINESS_INTERVAL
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
        # Geometry says the panes fit; this says the daemons behind them answer.
        let silent = (team_await_roster $team_name $roster)
        if not ($silent | is-empty) {
            error make { msg: $"no agent card answered for ($silent | str join ', ') within ($READINESS_DEADLINE)" }
        }
        team_finish $team_name $label $workspace.tab_id $workspace.workspace_id $panes $roster
    } catch {|failure|
        do $port.abandon $workspace.tab_id
        error make { msg: $failure.msg }
    }
}

# ─── dismiss ───────────────────────────────────────────────────────────────

# The dismiss flow: authorize, close the workspace through the port, then clear
# the team record. The close is best-effort — a tab already gone is nothing to
# close — so the state clear is the flow's only remaining failure.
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

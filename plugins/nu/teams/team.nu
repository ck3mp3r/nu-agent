use guard.nu *
use state.nu *

# ─── personas ──────────────────────────────────────────────────────────────

# The member personas a spawn launches when the caller names none, in pane order.
# The orchestrator leads the team and is never a member.
const DEFAULT_PERSONAS = [developer researcher reviewer]

# ─── naming ────────────────────────────────────────────────────────────────

# The longest team name the fold keeps, in characters. The mDNS hostname label has
# 63 bytes, and a member name spends the rest on its persona and ordinal suffix.
const TEAM_NAME_MAX_CHARS = 40

# The team name a label becomes: lowercase, every character outside [a-z0-9]
# folded to a hyphen, hyphen runs collapsed, edge hyphens trimmed, then capped
# from the end. A label that folds away is refused before any multiplexer is
# touched.
export def team_name_from_label [label: string] {
    let folded = ($label
        | str lowercase
        | str replace --all --regex '[^a-z0-9]' '-'
        | str replace --all --regex '-+' '-'
        | str trim --char '-')
    if $folded == "" {
        error make { msg: $"label has no name-legal characters: ($label)" }
    }
    let capped = (if ($folded | str length) > $TEAM_NAME_MAX_CHARS {
        $folded | str substring 0..<$TEAM_NAME_MAX_CHARS
    } else {
        $folded
    })
    $capped | str trim --char '-'
}

# The key one member's persona becomes: the persona while no member holds it, else
# the first free ordinal suffix — `developer-2`, `developer-3`... A member's
# daemon name is the team name joined to this key, and its URL file is named after
# the same key.
def team_member_key [persona: string, taken: list] {
    if not ($persona in $taken) {
        return $persona
    }
    mut ordinal = 2
    loop {
        let candidate = $"($persona)-($ordinal)"
        if not ($candidate in $taken) {
            return $candidate
        }
        $ordinal = $ordinal + 1
    }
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

# The spawn flow: authorize, derive the team name, settle the persona list, then
# drive the muxer port and commit the team record. The muxer is chosen once and
# never named again.
export def team_spawn_flow [label: string, personas?: list<string>] {
    team_guard
    let team_name = (team_name_from_label $label)
    let requested = ($personas | default $DEFAULT_PERSONAS)
    let state = (teams_state_read)
    if $state.team? != null {
        error make { msg: "a team is active; run /team dismiss first" }
    }
    # The list is settled before any multiplexer call, so a refused spawn leaves
    # no tab behind and no state written.
    if ($requested | is-empty) {
        error make { msg: "no members requested" }
    }
    let available = (agent-config personas | get personas)
    let unknown = ($requested | where {|persona| not ($persona in $available)})
    if not ($unknown | is-empty) {
        let named = (if ($available | is-empty) { "none" } else { $available | str join ', ' })
        error make { msg: $"unknown persona: ($unknown | str join ', '); available personas: ($named)" }
    }
    let port = $env.TEAMS_PORT
    # The roster the readiness poll walks holds each member's key: the URL file a
    # daemon publishes is named `<team>-<key>.url`, so two members of one persona
    # are polled apart.
    mut roster = []
    mut members = []
    for persona in $requested {
        let key = (team_member_key $persona $roster)
        $roster = ($roster | append $key)
        $members = ($members | append {persona: $persona, name: $"($team_name)-($key)"})
    }
    let launches = ($members | each {|member|
        {member: $member.name, args: ["^agent" "a2a" "--agent" $member.persona "--name" $member.name]}
    })
    let cwd = $env.PWD
    let workspace = (do $port.create $label $cwd)
    try {
        # A tab that landed in another workspace sits nowhere the caller can reach,
        # so the spawn drops it. A session that names no workspace (rex) is not
        # checked: the port answers a session name there.
        let home = ($env.HERDR_WORKSPACE_ID? | default "")
        if ($home != "") and ($workspace.workspace_id != $home) {
            error make { msg: $"the tab landed in workspace ($workspace.workspace_id), not the pane's workspace ($home)" }
        }
        let panes = (do $port.mount $workspace.root_pane $launches $cwd)
        do $port.verify $label $panes $roster
        # Geometry says the panes fit; this says the daemons behind them answer.
        let silent = (team_await_roster $team_name $roster)
        if not ($silent | is-empty) {
            error make { msg: $"no agent card answered for ($silent | str join ', ') within ($READINESS_DEADLINE)" }
        }
        team_finish $team_name $label $workspace.tab_id $workspace.workspace_id $panes $members
    } catch {|failure|
        do $port.abandon $workspace.tab_id
        error make { msg: $failure.msg }
    }
}

# ─── add ───────────────────────────────────────────────────────────────────

# Adding one member to a live team: derive the next free name, split the chain's
# last pane, run the daemon, rebalance the widths, wait for the new card, then
# commit the record. A step that fails before the commit takes back the pane and
# the URL file it made, so the record never names a member the tab cannot reach.
export def team_add_flow [persona: string] {
    team_guard
    let state = (teams_state_read)
    let team = ($state.team?)
    if $team == null {
        error make { msg: "no active team for this pane" }
    }
    let available = (agent-config personas | get personas)
    if not ($persona in $available) {
        let named = (if ($available | is-empty) { "none" } else { $available | str join ', ' })
        error make { msg: $"unknown persona: ($persona); available personas: ($named)" }
    }
    let port = $env.TEAMS_PORT
    let prefix = $"($team.name)-"
    let keys = ($team.members | each {|member| $member.name | str substring ($prefix | str length).. })
    let key = (team_member_key $persona $keys)
    let name = $"($team.name)-($key)"
    let url_file = ((team_agents_root) | path join $"($name).url")
    let cwd = $env.PWD
    let args = ["^agent" "a2a" "--agent" $persona "--name" $name]
    let new_pane = (do $port.split_member ($team.panes | last | get pane_id) $cwd)
    try {
        do $port.run_member $new_pane $args
        let panes = ($team.panes | append {pane_id: $new_pane, member: $name})
        do $port.rebalance $panes
        do $port.verify $team.label $panes ($keys | append $key)
        # Geometry says the panes fit; this says the daemon behind the new one answers.
        let silent = (team_await_roster $team.name [$key])
        if not ($silent | is-empty) {
            error make { msg: $"no agent card answered for ($name) within ($READINESS_DEADLINE)" }
        }
        let members = ($team.members | append {persona: $persona, name: $name})
        let record = ($team | upsert panes $panes | upsert members $members)
        teams_state_write ((teams_state_read) | upsert team $record)
        {
            name: $team.name
            label: $team.label
            tab_id: $team.tab_id
            workspace_id: $team.workspace_id
            panes: $panes
            members: $members
        }
    } catch {|failure|
        do $port.close_member $new_pane
        rm -f $url_file
        error make { msg: $failure.msg }
    }
}

# ─── remove ────────────────────────────────────────────────────────────────

# Removing one member from a live team: resolve it by name from the record, close
# its pane best-effort, prune its URL file, rebalance the survivors against the
# layout the close left, and commit the record without the member. A pane already
# gone is nothing to close, so the state write is the flow's remaining failure.
export def team_remove_flow [member: string] {
    team_guard
    let state = (teams_state_read)
    let team = ($state.team?)
    if $team == null {
        error make { msg: "no active team for this pane" }
    }
    let members = ($team.members | where name != $member)
    if ($members | length) == ($team.members | length) {
        let named = ($team.members | each {|present| $present.name } | str join ', ')
        error make { msg: $"unknown member: ($member); members: ($named)" }
    }
    if ($members | is-empty) {
        error make { msg: "the last member cannot be removed; use /team dismiss" }
    }
    let port = $env.TEAMS_PORT
    let panes = ($team.panes | where member != $member)
    let pane = ($team.panes | where member == $member | first)
    if $pane != null {
        do $port.close_member $pane.pane_id
    }
    # The URL file outlives its daemon (the close is a hard kill), so the record's
    # former member leaves no address behind for a readiness probe to trust.
    rm -f ((team_agents_root) | path join $"($member).url")
    # The close leaves a new split tree, and a surviving split grows: rebalance
    # reads that layout itself and drives each split from its left member.
    do $port.rebalance $panes
    let record = ($team | upsert panes $panes | upsert members $members)
    teams_state_write ((teams_state_read) | upsert team $record)
    {
        name: $team.name
        label: $team.label
        tab_id: $team.tab_id
        workspace_id: $team.workspace_id
        panes: $panes
        members: $members
    }
}

# ─── dismiss ───────────────────────────────────────────────────────────────

# The dismiss flow: authorize, close the workspace through the port, then clear
# the team record. The close is best-effort — a tab already gone is nothing to
# close — so the state clear is the flow's only remaining failure.
export def team_dismiss_flow [] {
    team_guard
    let port = $env.TEAMS_PORT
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

# The status flow: report the active team, the persona list a bare spawn launches,
# and the personas the session can spawn. No guard: a bare /team reports, it does
# not mutate.
export def team_status_flow [] {
    let state = (teams_state_read)
    {
        active: ($state.team?)
        default-personas: $DEFAULT_PERSONAS
        available-personas: (agent-config personas | get personas)
    }
}

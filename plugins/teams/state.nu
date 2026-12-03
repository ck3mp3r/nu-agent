# ─── state ─────────────────────────────────────────────────────────────────

# One state file per pane key, under the cache root. A herdr pane id is
# workspace-prefixed per server, so the session qualifies it; outside a
# multiplexer both parts default to "local". `NU_AGENT_CACHE_HOME` and the XDG
# ladder both name a cache ROOT, never the application directory: the plain
# `nu-agent` joins the root on every leg, and `teams` follows it. Unset, the
# ladder ends at `$HOME/.cache`. Build-flavor isolation is not carried, so a dev
# build shares the plain `nu-agent` teams tree unless its variable points at a
# dedicated root. The session env passes the process environment through as it
# is, so no seeding lands here.
def teams_state_path [] {
    let session = ($env.HERDR_SESSION? | default "local")
    let pane = ($env.HERDR_PANE_ID? | default "local")
    let root = (($env.NU_AGENT_CACHE_HOME? | default ($env.XDG_CACHE_HOME? | default ($env.HOME | path join ".cache"))) | path join "nu-agent")
    $root | path join "teams" | path join $"($session):($pane).json"
}

# The pane's state: the persona last seen, and the active team. A pane that has
# never written a state file answers the empty record.
export def teams_state_read [] {
    let path = (teams_state_path)
    if not ($path | path exists) {
        return { agent: null, model: null, team: null }
    }
    open $path
}

export def teams_state_write [state: record] {
    let path = (teams_state_path)
    let tmp = ($"($path).tmp")
    mkdir ($path | path dirname)
    try {
        $state | to json | save --force $tmp
        mv --force $tmp $path
    } catch {|err|
        rm -f $tmp
        error make { msg: $err.msg }
    }
}

# Clearing the team keeps the persona: the pane stays the same session.
export def teams_state_clear_team [] {
    let state = ((teams_state_read) | upsert team null)
    teams_state_write $state
    $state
}

# The persona the lifecycle handlers last saw, written beside the team.
export def teams_state_record_persona [context: record] {
    let state = ((teams_state_read) | upsert agent ($context.agent?) | upsert model ($context.model?))
    teams_state_write $state
}

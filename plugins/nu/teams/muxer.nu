use herdr.nu *
use rex.nu *

# ─── muxer ─────────────────────────────────────────────────────────────────

# The session's multiplexer port: the herdr port, the rex port scoped to its
# block, or the refusal of a session that runs in no multiplexer. The composition
# root calls this once, when the plugin loads, and keeps the answer in
# `$env.TEAMS_PORT`; no flow resolves a multiplexer again.
export def teams_port [] {
    if ($env.HERDR_SOCKET_PATH? != null) and ($env.HERDR_PANE_ID? != null) {
        return (herdr_port)
    }
    if $env.REX_BLOCK? != null {
        return (rex_port)
    }
    error make { msg: "no supported multiplexer detected" }
}

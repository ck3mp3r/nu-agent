use herdr.nu *
use rex.nu *

# ─── muxer ─────────────────────────────────────────────────────────────────

# The multiplexer port the spawn flow drives, or a refusal.
export def team_muxer [] {
    if ($env.HERDR_SOCKET_PATH? != null) and ($env.HERDR_PANE_ID? != null) {
        return (herdr_port)
    }
    if $env.REX_BLOCK? != null {
        return (rex_port)
    }
    error make { msg: "no supported multiplexer detected" }
}

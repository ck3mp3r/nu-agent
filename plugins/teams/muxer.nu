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

# The multiplexer port the add flow drives, or a refusal: adding a member needs
# the split and resize verbs, and the rex port carries neither yet.
export def team_add_muxer [] {
    if ($env.HERDR_SOCKET_PATH? != null) and ($env.HERDR_PANE_ID? != null) {
        return (herdr_port)
    }
    error make { msg: "adding a member needs the herdr multiplexer" }
}

# The multiplexer port the remove flow drives, or a refusal: removing a member
# needs the pane close and resize verbs, and the rex port carries neither yet.
export def team_remove_muxer [] {
    if ($env.HERDR_SOCKET_PATH? != null) and ($env.HERDR_PANE_ID? != null) {
        return (herdr_port)
    }
    error make { msg: "removing a member needs the herdr multiplexer" }
}

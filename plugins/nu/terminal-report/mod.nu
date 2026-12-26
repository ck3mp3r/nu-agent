def plugin_manifest [] {
    {
        name: "terminal-report"
        version: "0.1.0"
        capabilities: [
            "on_agent_started"
            "on_turn_started"
            "on_turn_completed"
            "on_agent_stopped"
            "on_permission_requested"
            "on_permission_decision_timed_out"
            "on_permission_decision_submitted"
            "on_permission_request_cancelled"
            "on_permission_auto_resolved"
            "on_permission_decision_ignored"
            "on_agent_switched"
        ]
        tools: []
    }
}

# Lifecycle signals to the surrounding multiplexer, for the two terminals this
# repo configures: herdr's pane protocol, and Rex's Program Status Protocol
# (OSC 7501). Each side returns when its marker variable is absent, so the
# plugin is a no-op anywhere else. Failures are swallowed: a turn must never
# depend on the terminal understanding the report.
const AGENT_ID = 'nu-a'

# ─── shared ───────────────────────────────────────────────────────────────

def agent_label [agent?: any] {
    if $agent == null { $AGENT_ID } else { $"($AGENT_ID): ($agent)" }
}

# Free text is one line for both protocols: herdr prints it, OSC 7501 forbids
# control characters outright and takes it base64'd.
def flatten [text: any limit: int] {
    let flat = ($text | into string | str replace --all --regex '\s+' ' ' | str trim)
    $flat | str substring 0..<$limit
}

# OSC 7501 values exclude ':' and ';' and control characters.
def sanitize [text: any limit: int] {
    let clean = ($text | into string | str replace --all --regex '[^A-Za-z0-9_.,+/=-]+' '-')
    $clean | str substring 0..<$limit
}

# ─── herdr ──────────────────────────────────────────────────────────────────

def herdr_report [state: string message?: any agent?: any] {
    let pane = $env.HERDR_PANE_ID?
    if $pane == null { return }
    let bin = ($env.HERDR_BIN_PATH? | default 'herdr')
    let args = ([
        "pane"
        "report-agent"
        $pane
        --source
        nu-agent
        --agent
        (agent_label $agent)
        --state
        $state
        --seq
        (date now | into int)
    ] ++ (if $message == null { [] } else { [--message (flatten $message 79)] }))
    try { ^$bin ...$args }
}

def herdr_release [agent?: any] {
    let pane = $env.HERDR_PANE_ID?
    if $pane == null { return }
    let bin = ($env.HERDR_BIN_PATH? | default 'herdr')
    try { ^$bin pane release-agent $pane --source nu-agent --agent (agent_label $agent) }
}

# ─── rex ───────────────────────────────────────────────────────────────────

# The report belongs to the terminal the agent runs in. The plugin runner
# captures the handler's stdout, so it is not usable there — but the controlling
# terminal is: /dev/tty needs no probe, because a plugin that runs in a terminal
# always has one.
def rex_emit [body: string] {
    let esc = (char -u '1b')
    try { ^printf '%s' $"($esc)]7501;($body)($esc)\\" out> /dev/tty }
}

# Every report replaces its record, so app travels with each one.
def rex_report [state: string message?: any agent?: any kind?: any] {
    if $env.REX_BLOCK? == null { return }
    let app = (if $agent == null { $AGENT_ID } else { sanitize $agent 32 })
    let pairs = ([$'state=($state)' $'app=($app)']
        | append (if $kind == null { [] } else { [$'kind=(sanitize $kind 16)'] })
        | append (if $message == null { [] } else { [$'msg=(flatten $message 200 | encode base64)'] }))
    rex_emit ($pairs | str join ':')
}

# ─── events ────────────────────────────────────────────────────────────────

def on_agent_started [context] {
    herdr_report idle null $context.agent?
    rex_report idle null $context.agent?
}

def on_turn_started [context] {
    herdr_report working $context.prompt $context.agent?
    rex_report working $context.prompt $context.agent?
}

def on_turn_completed [context] {
    # herdr has no finished state; Rex distinguishes done from idle so the result
    # stays visible in the session picker until looked at.
    herdr_report idle null $context.agent?
    rex_report done 'Finished this turn' $context.agent?
}

def on_permission_requested [context] {
    herdr_report blocked null $context.agent?
    rex_report blocked $context.prompt $context.agent? permission
}

def on_permission_decision_timed_out [context] {
    herdr_report working null $context.agent?
    rex_report working null $context.agent?
}

def on_permission_decision_submitted [context] {
    herdr_report working null $context.agent?
    rex_report working null $context.agent?
}

def on_permission_request_cancelled [context] {
    herdr_report idle null $context.agent?
    rex_report idle null $context.agent?
}

def on_permission_auto_resolved [context] {
    herdr_report working null $context.agent?
    rex_report working $"Auto-resolved ($context.payload?.action? | default unknown)" $context.agent?
}

def on_permission_decision_ignored [context] {
    # A stale or duplicate decision never changes the gate state; the helpers'
    # marker guards make the no-op safe.
}

def on_agent_switched [context] {
    herdr_report idle null $context.agent?
    rex_report idle null $context.agent?
}

def on_agent_stopped [context] {
    herdr_release $context.agent?
    rex_report clear null $context.agent?
}

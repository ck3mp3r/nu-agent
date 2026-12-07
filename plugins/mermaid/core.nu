# A width the host has not published reads as the default: the bridge answers 0
# until a surface publishes one, and a renderer must never divide a card by it.
export def normalize_width [width: int] {
    if $width <= 0 { 80 } else { $width }
}

# The viewport width the card is drawn into. The one bridge call in this script:
# everything below takes the width as a parameter, so a test can drive it.
export def read_width [] {
    normalize_width (agent-config terminal-width | get terminal-width)
}

# The verbatim fallback: say the source was not rendered, then print it as it
# arrived, one row per line. An unknown dialect is never silently empty.
export def fallback_card [content: string, width: int] {
    let header = "mermaid: unrendered — source follows"
    let source = ($content | lines)
    [$header ...$source] | str join "\n"
}

# A label cut to a budget of graphemes, the last cell of it being `…`. The budget is
# the cells the label may occupy, and the cut is never empty: with two cells or
# more one label character survives beside the `…`, so a narrow card still names
# the box it drew; with one cell the `…` stands alone, which still says text was
# dropped.
export def label_cut [label: string, budget: int] {
    let span = ($label | str length -g)
    if $span <= $budget { return $label }
    if $budget <= 1 { return "…" }
    let keep = ([($budget - 2) 0] | math max)
    ($label | str substring -g 0..$keep) + "…"
}

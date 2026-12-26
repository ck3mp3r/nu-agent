use ../core.nu *

# The directions a flowchart header may name. A header that omits one flows top
# to bottom, which is mermaid's own default.
export const FLOW_DIRECTIONS = ["LR" "RL" "TB" "BT"]

# The statements of a block: one per line, each line split on `;`, trimmed, the
# empty ones and the `%%` comment lines dropped. Every family reads a block through
# this. Each statement carries the 1-based physical source line it was written on: a
# `;` writes two statements on one line, so a reject names that line rather than the
# statement's index. A leading frontmatter block is dropped first, and the lines it
# took still count. The comment test is whole-line after the trim, which is
# mermaid's own rule: a `%%` inside a node label (`A[%% text]`) or an edge-pipe label
# (`A -->|%%| B`) starts with the id, not with `%%`, so the label text stays.
export def statements_of [content: string] {
    let body = (strip_frontmatter $content)
    let dropped = (($content | lines | length) - ($body | lines | length))
    $body
    | lines
    | enumerate
    | each { |row|
        $row.item
        | split row ";"
        | each { |statement| {line: ($row.index + 1 + $dropped), statement: ($statement | str trim)} }
    }
    | flatten
    | where { |entry|
        let statement = ($entry | get statement)
        $statement != "" and not ($statement | str starts-with "%%")
    }
}

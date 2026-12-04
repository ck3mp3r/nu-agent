# A mermaid plugin: `write_diagram` renders a diagram and writes it to a file,
# and `write_diagram_preview` renders the same content for the terminal before the
# host asks permission. The preview writes nothing: it is the card a user reads
# while deciding, so it only renders.

def plugin_manifest [] {
    {
        name: "mermaid"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "write_diagram"
                description: "Write a mermaid diagram to a file."
                preview: "write_diagram_preview"
                parameters: {
                    type: "object"
                    properties: {
                        content: {
                            type: "string"
                            description: "The mermaid diagram source."
                        }
                        path: {
                            type: "string"
                            description: "The file to write the diagram to."
                        }
                    }
                    required: ["content" "path"]
                }
            }
        ]
    }
}

# The mermaid subset this plugin reads: `graph <dir>; A-->B; B-->C`. Every
# statement is trimmed, the header is the first one, and the edges are read off
# the `-->` tokens, so everything below is derived from `content` alone.
def render_diagram [content: string] {
    let statements = (
        $content
        | split row ";"
        | each { |statement| $statement | str trim }
        | where { |statement| $statement != "" }
    )
    let edges = ($statements | where { |statement| $statement | str contains "-->" })
    let header = (if ($statements | is-empty) { "graph" } else { $statements | first })
    let nodes = (
        $edges
        | each { |edge| $edge | split row "-->" | each { |node| $node | str trim } }
        | flatten
        | uniq
    )
    let node_line = ($nodes | str join ", ")
    let edge_lines = (
        $edges
        | str replace --all "-->" " --> "
        | each { |edge| $"  ($edge)" }
    )
    [
        $header
        $"nodes: ($node_line)"
        "edges:"
        ...$edge_lines
    ] | str join "\n"
}

# The pre-gate card: the same rendering `write_diagram` writes. `path` is
# declared because the host passes the tool's own arguments to the preview; the
# card shows the content, and writes nothing.
def write_diagram_preview [content: string, path: string] {
    render_diagram $content
}

# The declared tool: render, save, then answer. The save is real — the file at
# `path` holds the rendered diagram — and its own error is the failure the call
# reports, so a path the process cannot write never answers a "wrote". The result
# is silent: the preview already showed the diagram, and "wrote" is a model fact,
# not something to draw over the card.
def write_diagram [content: string, path: string] {
    let display = (render_diagram $content)
    $display | save --raw --force $path
    { result: $"wrote ($path)" }
}

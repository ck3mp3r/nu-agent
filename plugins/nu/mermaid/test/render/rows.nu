# The rows box's cases: a node record carrying member rows draws a box a row per
# member taller, and the layer walk sizes and anchors it like any other node. The
# graphs here are synthetic records of the shape `flow_graph_of` answers, drawn
# through `flow_rows_tb`. This file is sourced into `test/render.nu` after the plugin
# itself, so every case here sees the same renderer and the same helpers. Run the
# suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.
use ../../rows-tb *
use ../../draw.nu *

# A box carrying a rule row and two text rows draws its title row, the rule, and the
# two member rows, all inside its walls, the members centred between them.
def test_rows_box_paints_title_rule_and_members [] {
    let graph = {
        dir: "TB"
        state: false
        nodes: [
            {name: "Animal", label: "Animal", shape: "", bar: "", rows: [{kind: "rule", text: ""}, {kind: "text", text: "+name"}, {kind: "text", text: "+age"}]}
        ]
        edges: []
    }
    let expected = "┌────────┐\n│ Animal │\n├────────┤\n│ +name  │\n│  +age  │\n└────────┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $expected
}

# A rule row that names its member set carries the text between the dividers: the
# rule spans the box and the text stands centred over it.
def test_rows_box_rule_row_carries_its_text [] {
    let graph = {
        dir: "TB"
        state: false
        nodes: [
            {name: "A", label: "A", shape: "", bar: "", rows: [{kind: "rule", text: "Members"}, {kind: "text", text: "+x"}]}
        ]
        edges: []
    }
    let expected = "┌─────────┐\n│ A       │\n├─Members─┤\n│   +x    │\n└─────────┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $expected
}

# A layer mixing a rows box, a plain box and a bar lines its walls up: every box
# starts on the band's top row, and the taller box reaches past the plain one.
def test_rows_box_mixed_layer_aligns_the_walls [] {
    let graph = {
        dir: "TB"
        state: false
        nodes: [
            {name: "P", label: "P", shape: "", bar: ""}
            {name: "R", label: "R", shape: "", bar: "", rows: [{kind: "rule", text: ""}, {kind: "text", text: "m"}]}
            {name: "F", label: "", shape: "", bar: "fork"}
        ]
        edges: []
    }
    let expected = "┌───┐  ┌───┐  ═════\n│ P │  │ R │\n└───┘  ├───┤\n       │ m │\n       └───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $expected
}

# The edges meeting a rows box bind at its walls: a connector leaving it drops from
# the box's last row, and one arriving heads into the box's top border, past the rows
# the box carries.
def test_rows_box_edge_anchors_at_its_walls [] {
    let out = {
        dir: "TB"
        state: false
        nodes: [
            {name: "R", label: "R", shape: "", bar: "", rows: [{kind: "text", text: "m"}]}
            {name: "A", label: "A", shape: "", bar: ""}
        ]
        edges: [{from: "R", to: "A", label: "", dashed: false, thick: false, from_end: "none", to_end: "arrow"}]
    }
    let dropped = "┌───┐\n│ R │\n│ m │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ A │\n└───┘"
    assert equal ((flow_rows_tb $out false) | str join "\n") $dropped
    let into = {
        dir: "TB"
        state: false
        nodes: [
            {name: "P", label: "P", shape: "", bar: ""}
            {name: "R", label: "R", shape: "", bar: "", rows: [{kind: "text", text: "m"}]}
        ]
        edges: [{from: "P", to: "R", label: "", dashed: false, thick: false, from_end: "none", to_end: "arrow"}]
    }
    let headed = "┌───┐\n│ P │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ R │\n│ m │\n└───┘"
    assert equal ((flow_rows_tb $into false) | str join "\n") $headed
}

# A member row longer than the box that holds it cuts with `…` the way a label does,
# leaving the walls whole.
def test_rows_box_member_row_cuts_to_its_span [] {
    let grid = (grid_new 4 8)
    let drawn = (
        flow_rows_box $grid 0 0 8 "T" [{kind: "text", text: "averylongtext"}] false 8
        | each { |row| $row | str join "" | str trim --right }
        | str join "\n"
    )
    let expected = "┌──────┐\n│ T    │\n│ ave… │\n└──────┘"
    assert equal $drawn $expected
}

# The two-cell edge ends' cases: a composed end draws its head at the box wall and its
# tail one cell back along the run, and the channel the walkers keep is the depth the
# family passes — four cells at an er relation so both pairs stand, the landed two at
# every other caller. This file is sourced into `test/render.nu` after the plugin
# itself, so every case here sees the same renderer and the same helpers. Run the
# suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.
use ../../rows-tb *
use ../../rows-lr.nu *

# One pair of boxes joined by one edge carrying the named end kinds.
def pair_edge [from_end: string, to_end: string] {
    {
        dir: "TB"
        state: false
        nodes: [
            {name: "A", label: "A", shape: "", bar: ""}
            {name: "B", label: "B", shape: "", bar: ""}
        ]
        edges: [
            {from: "A", to: "B", label: "", dashed: false, thick: false, from_end: $from_end, to_end: $to_end}
        ]
    }
}

# The bar pair `||`: two bars across the run, the head under the source's border and
# the tail one row further down, the channel run below them; across a horizontal run
# the pair reads `┃┃` at the target wall, the run `──` before it.
def test_ends_pair_bar_bar [] {
    let down = (pair_edge "bar-bar" "arrow")
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $down false 4) | str join "\n") $expected
    let across = (pair_edge "none" "bar-bar")
    let paired = "┌───┐    ┌───┐\n│ A │──┃┃│ B │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $across false 4) | str join "\n") $paired
}

# The bar-then-circle pair `|o`: the bar at the wall and the circle one cell back.
def test_ends_pair_bar_circle [] {
    let down = (pair_edge "bar-circle" "arrow")
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  o\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $down false 4) | str join "\n") $expected
    let across = (pair_edge "none" "bar-circle")
    let paired = "┌───┐    ┌───┐\n│ A │──o┃│ B │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $across false 4) | str join "\n") $paired
}

# The foot-then-circle pair `}o`: the crow's foot at the wall and the circle one cell
# back, which is `<o` read from the box across a horizontal run.
def test_ends_pair_foot_circle [] {
    let down = (pair_edge "foot-circle" "arrow")
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ⌄\n  o\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $down false 4) | str join "\n") $expected
    let across = (pair_edge "none" "foot-circle")
    let paired = "┌───┐    ┌───┐\n│ A │──o<│ B │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $across false 4) | str join "\n") $paired
}

# The foot-then-bar pair `}|`: the crow's foot at the wall and the bar one cell back,
# which is `<┃` read from the box across a horizontal run.
def test_ends_pair_foot_bar [] {
    let down = (pair_edge "foot-bar" "arrow")
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ⌄\n  ━\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $down false 4) | str join "\n") $expected
    let across = (pair_edge "none" "foot-bar")
    let paired = "┌───┐    ┌───┐\n│ A │──┃<│ B │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $across false 4) | str join "\n") $paired
}

# Both ends of one run at the channel depth of four: the four cells read source head,
# source tail, target tail, target head, down the rows and across the columns.
def test_ends_pair_both_ends_at_depth_four [] {
    let graph = (pair_edge "bar-bar" "foot-circle")
    let down = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  o\n  ⌄\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false 4) | str join "\n") $down
    let across = "┌───┐    ┌───┐\n│ A │┃┃o<│ B │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $graph false 4) | str join "\n") $across
}

# Both mirrors: BT turns the pair's foot to `⌃` and keeps the pairs in box-nearest
# order, and RL turns the `<` to `>` with each pair still reading from its box.
def test_ends_pair_mirrors_bt_and_rl [] {
    let graph = (pair_edge "bar-bar" "foot-circle")
    let up = "┌───┐\n│ B │\n└───┘\n  ⌃\n  o\n  ━\n  ━\n┌─┴─┐\n│ A │\n└───┘"
    assert equal ((flow_rows_tb $graph true 4) | str join "\n") $up
    let mirrored = "┌───┐    ┌───┐\n│ B │>o┃┃│ A │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $graph true 4) | str join "\n") $mirrored
}

# The landed depth of two renders the same one-cell cards byte-for-byte: the default
# channel closes the bands up no further than it always has.
def test_ends_pair_default_channel_keeps_one_cell_cards [] {
    let graph = (pair_edge "none" "arrow")
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $expected
    assert equal ((flow_rows_tb $graph false 2) | str join "\n") $expected
    let across = "┌───┐  ┌───┐\n│ A │─▶│ B │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph false 2) | str join "\n") $across
}

# The er relations that name the pairs: the bar pair at the source entity and the
# foot-then-circle pair at the target entity in one card, and the tail standing over
# the rail cell a turned run leaves under it.
def test_ends_pair_in_er_relations [] {
    let plain = "erDiagram\n A ||--o{ B : r"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  o\n  ⌄ r\n┌───┐\n│ B │\n└───┘"
    assert equal (render $plain 80) $expected
    let turned = "erDiagram\n CUSTOMER ||..o{ ORDER : places"
    let over = "┌──────────┐\n│ CUSTOMER │\n└────┬─────┘\n    ┌┘\n    ┆\n    o\n    ⌄ places\n┌───────┐\n│ ORDER │\n└───────┘"
    assert equal (render $turned 80) $over
}

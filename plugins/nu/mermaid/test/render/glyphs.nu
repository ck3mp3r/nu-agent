# The edge end glyphs' cases: the triangle, the filled and open diamond, the bar and
# the crow's foot, each drawn by a synthetic graph record the way a family's pair
# would hand it over, in the four directions the layout reads. This file is sourced
# into `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.
use ../../rows-tb *
use ../../rows-lr.nu *

# One pair of boxes joined by one edge of the named ends, the direction the card is
# drawn in carried by the graph record's own field.
def glyph_edge [from_end: string, to_end: string, dashed: bool] {
    {
        dir: "TB"
        state: false
        nodes: [
            {name: "A", label: "A", shape: "", bar: ""}
            {name: "B", label: "B", shape: "", bar: ""}
        ]
        edges: [
            {from: "A", to: "B", label: "", dashed: $dashed, thick: false, from_end: $from_end, to_end: $to_end}
        ]
    }
}

# An edge carrying an arrow at its target and a filled diamond at its source: the
# diamond takes the cell under the source's border and the arrow keeps its head.
def test_glyph_chain_arrow_and_diamond [] {
    let graph = (glyph_edge "diamond-fill" "arrow" false)
    let down = "┌───┐\n│ A │\n└─┬─┘\n  ◆\n  ▼\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $down
    let across = "┌───┐  ┌───┐\n│ A │◆▶│ B │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph false 2) | str join "\n") $across
}

# The open triangle keeps its cell in either direction: the character reads the same
# stood on its side as it does upright.
def test_glyph_triangle_open_end [] {
    let graph = (glyph_edge "none" "triangle-open" false)
    let down = "┌───┐\n│ A │\n└─┬─┘\n  │\n  △\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $down
    let across = "┌───┐  ┌───┐\n│ A │─△│ B │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph false 2) | str join "\n") $across
}

# An open diamond at each end of the run draws its own glyph in both cells.
def test_glyph_diamond_open_ends [] {
    let graph = (glyph_edge "diamond-open" "diamond-open" false)
    let down = "┌───┐\n│ A │\n└─┬─┘\n  ◇\n  ◇\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $down
    let across = "┌───┐  ┌───┐\n│ A │◇◇│ B │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph false 2) | str join "\n") $across
}

# A bar spans the run it ends, so its cell reads the axis: `━` across a vertical run
# and `┃` across a horizontal one.
def test_glyph_bar_ends [] {
    let graph = (glyph_edge "bar" "bar" false)
    let down = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $down
    let across = "┌───┐  ┌───┐\n│ A │┃┃│ B │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph false 2) | str join "\n") $across
}

# The crow's foot is one cell: `⌄` on a vertical run and `<` on a horizontal one, and
# each mirrors back through the flip map the direction it is read from brings.
def test_glyph_foot_mirrors_by_direction [] {
    let graph = (glyph_edge "none" "foot" false)
    let down = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ⌄\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $down
    let across = "┌───┐  ┌───┐\n│ A │─<│ B │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph false 2) | str join "\n") $across
    let up = "┌───┐\n│ B │\n└───┘\n  ⌃\n  │\n┌─┴─┐\n│ A │\n└───┘"
    assert equal ((flow_rows_tb $graph true) | str join "\n") $up
    let mirrored = "┌───┐  ┌───┐\n│ B │>─│ A │\n└───┘  └───┘"
    assert equal ((flow_rows_lr $graph true 2) | str join "\n") $mirrored
}

# A dotted run keeps its dash glyph in the cells the ends leave, and a diamond end
# stands solid over it: an end glyph is a solid cell.
def test_glyph_dashed_edge_keeps_its_diamond [] {
    let graph = (glyph_edge "none" "diamond-fill" true)
    let down = "┌───┐\n│ A │\n└─┬─┘\n  ┆\n  ◆\n┌───┐\n│ B │\n└───┘"
    assert equal ((flow_rows_tb $graph false) | str join "\n") $down
}

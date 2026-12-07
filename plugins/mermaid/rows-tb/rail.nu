use ../draw.nu *

# A rail's dash run from `from` up to `to` on `row`: every cell joins the
# reservation and draws the arms both rails there hold, so a run crossing an
# earlier rail's vertical reads as one junction rather than as a dash laid over
# it. A cell a label holds is left alone: a run stops at the text instead of
# cutting the character that stands in it.
export def rail_run [grid: list, owned: list, labels: list, from: int, to: int, row: int, dashed: bool, thick: bool = false] {
    mut out = $grid
    mut cells = $owned
    for at in $from..<$to {
        if (rail_label_holds $labels $at $row 1) { continue }
        $cells = (rail_own $cells $at $row true true false false $dashed $thick)
        $out = (grid_put $out $at $row (rail_glyph $cells $at $row))
    }
    {grid: $out, owned: $cells}
}

# Whether the `span` cells from `at` on `row` meet a cell a label holds.
export def rail_label_holds [labels: list, at: int, row: int, span: int] {
    $labels | any { |cell|
        ($cell | get row) == $row and ($cell | get at) < ($at + $span) and $at < ($cell | get to)
    }
}

# Whether a cell a label holds stands in the column `at` between the rows `from`
# and `to`, both ends included: the cells a descent would cut through.
export def rail_label_crosses [labels: list, at: int, from: int, to: int] {
    $labels | any { |cell|
        ($cell | get row) >= $from
        and ($cell | get row) <= $to
        and ($cell | get at) <= $at
        and $at < ($cell | get to)
    }
}

# A run of `count` cells holding `ch`.
export def flow_repeat [ch: string, count: int] {
    let size = ([$count 0] | math max)
    (0..<($size) | each { $ch } | str join)
}

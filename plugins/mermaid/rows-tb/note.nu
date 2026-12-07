# The state family's note rows: the cells a note makes its band give its state, the
# one row a note draws, and the split between the notes a band holds and the ones no
# band does. A note is an annotation of the band it stands in — it declares no box,
# no border and no connector — so it widens the band it stands in and leaves the
# state's box, the bar run's span and every line geometry exactly as they were.
use ../core.nu *
use ../draw.nu *

# The widest `note: ` row a group of notes draws, its prefix and the cell of padding
# either side of it included, and nothing at all for a block that holds none.
export def flow_note_need [texts: list] {
    if ($texts | is-empty) { return 0 }
    ($texts | each { |text| ($text | str length -g) + 8 } | math max)
}

# The cells a state's band gives it: its box's own width, or the width of a note row
# it carries when that is wider. The band grows for the note; the box keeps the size
# its label gives it.
export def flow_note_cells [wide: int, texts: list] {
    ([$wide (flow_note_need $texts)] | math max)
}

# One `note: <text>` row drawn into `room` cells, which are the band's cells less a
# cell of padding at each end. A text too wide for them is cut with `…`.
export def flow_note_row [text: string, room: int] {
    "note: " + (label_cut $text ([($room - 6) 1] | math max))
}

# A state's note rows, drawn from `start` down, a cell in from the box's left wall and
# inside the cells its `span`-wide state's band gives it.
export def flow_note_plate [grid: list, texts: list, left: int, start: int, span: int, full: int] {
    let cells = (flow_note_cells $span $texts)
    mut out = $grid
    mut row = $start
    for text in $texts {
        $out = (flow_text $out (flow_note_row $text ($cells - 2)) ($left + 1) $row false $full)
        $row = $row + 1
    }
    $out
}

# The free notes: the notes naming an id no line declares, standing below every band
# and every rail, one row each, a cell in from the card's left edge.
export def flow_note_tail [grid: list, texts: list, start: int, full: int] {
    mut out = $grid
    mut row = $start
    for text in $texts {
        $out = (flow_text $out (flow_note_row $text ($full - 2)) 1 $row false $full)
        $row = $row + 1
    }
    $out
}

# The notes a block attaches, split by whether the id a note names is one the scope
# draws: `of` holds the texts of each state's notes in source order, and `free` the
# notes naming an id no line declares, which stand at the card's foot.
export def flow_notes_split [notes: list, names: list] {
    mut of = {}
    mut free = []
    for note in $notes {
        let held = ($note | get state)
        if $held in $names {
            $of = (
                $of | upsert $held (($of | get -o $held | default []) | append ($note | get text))
            )
        } else {
            $free = ($free | append ($note | get text))
        }
    }
    {of: $of, free: $free}
}

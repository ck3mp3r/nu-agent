//! The mouse gesture state machine under an injected clock: the press count a
//! double or triple click needs (Q12), the unit motion extends by (Q13), the
//! pointer it records for the autoscroll (Q17), and the release that tells a click
//! from a selection (Q10, Q23).

use std::time::{Duration, Instant};

use crate::state::mouse::{MouseGesture, PointerCell, Release};
use crate::state::selection::{CellHit, CellUnit, RowCells};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// The row width the test rows are laid out at.
const ROW_WIDTH: usize = 20;

/// One cell on plan row `row`, column `column`, of entry `entry`.
fn hit(entry: usize, row: usize, column: usize) -> CellHit {
    CellHit::new(
        entry,
        100 + entry as u64,
        row,
        column,
        RowCells::blank(ROW_WIDTH),
    )
}

/// The terminal cell a fixture's pointer rests on.
fn pointer(column: u16, row: u16) -> PointerCell {
    PointerCell { column, row }
}

// endregion: --- Test Support

#[test]
fn test_mouse_gesture_press_units_count_inside_the_window() -> Result<()> {
    // -- Setup & Fixtures: one cell pressed four times, 100 ms apart.
    let mut gesture = MouseGesture::default();
    let cell = hit(0, 2, 4);
    let start = Instant::now();

    // -- Exec & Check: one press a cell, two a word, three a row, and a fourth
    // stays on the row rather than starting over (Q1, Q12).
    let cases = [
        (0u64, CellUnit::Cell),
        (100, CellUnit::Word),
        (200, CellUnit::Row),
        (300, CellUnit::Row),
    ];
    for (millis, expected) in cases {
        let unit = gesture.press(&cell, start + Duration::from_millis(millis), pointer(4, 2));
        assert_eq!(unit, expected, "{millis} ms after the first press");
    }
    Ok(())
}

#[test]
fn test_mouse_gesture_a_press_past_the_window_starts_over() -> Result<()> {
    // -- Setup & Fixtures: one cell pressed, then pressed again after 400 ms.
    let mut gesture = MouseGesture::default();
    let cell = hit(0, 2, 4);
    let start = Instant::now();
    assert_eq!(gesture.press(&cell, start, pointer(4, 2)), CellUnit::Cell);

    // -- Exec
    let after_window = gesture.press(&cell, start + Duration::from_millis(400), pointer(4, 2));

    // -- Check: the window is 350 ms, so the second press is a fresh click.
    assert_eq!(after_window, CellUnit::Cell);

    // -- Exec & Check: a press on another cell inside the window is a fresh click
    // too — the streak needs the same cell.
    let mut gesture = MouseGesture::default();
    assert_eq!(gesture.press(&cell, start, pointer(4, 2)), CellUnit::Cell);
    let elsewhere = hit(0, 2, 9);
    assert_eq!(
        gesture.press(&elsewhere, start + Duration::from_millis(50), pointer(9, 2)),
        CellUnit::Cell
    );
    Ok(())
}

#[test]
fn test_mouse_gesture_drag_extends_by_the_pressed_unit() -> Result<()> {
    // -- Setup & Fixtures: a double click on one cell, then motion off it.
    let mut gesture = MouseGesture::default();
    let cell = hit(0, 2, 4);
    let far = hit(0, 5, 9);
    let start = Instant::now();
    gesture.press(&cell, start, pointer(4, 2));
    assert_eq!(
        gesture.press(&cell, start + Duration::from_millis(40), pointer(4, 2)),
        CellUnit::Word
    );

    // -- Exec
    let unit = gesture.drag(pointer(9, 5), Some(&far));

    // -- Check: the drag extends by the word run the double click matched (Q13).
    assert_eq!(unit, Some(CellUnit::Word));

    // -- Exec & Check: with no press there is no gesture to extend.
    let mut idle = MouseGesture::default();
    assert_eq!(idle.drag(pointer(9, 5), Some(&far)), None);
    Ok(())
}

#[test]
fn test_mouse_gesture_records_a_pointer_outside_the_pane_and_extends_nothing() -> Result<()> {
    // -- Setup & Fixtures: a press on a cell, then a drag below the pane.
    let mut gesture = MouseGesture::default();
    let cell = hit(0, 2, 4);
    gesture.press(&cell, Instant::now(), pointer(4, 2));
    assert_eq!(gesture.pointer(), Some(pointer(4, 2)));
    assert_eq!(gesture.held_unit(), Some(CellUnit::Cell));

    // -- Exec: the pointer leaves the pane's rows.
    let unit = gesture.drag(pointer(6, 30), None);

    // -- Check: nothing extends, the pointer is recorded for the autoscroll, and the
    // gesture is still held with its unit (Q15, Q17).
    assert_eq!(unit, None);
    assert_eq!(gesture.pointer(), Some(pointer(6, 30)));
    assert_eq!(gesture.held_unit(), Some(CellUnit::Cell));

    // -- Exec & Check: the release ends the gesture, so no pointer is left for the
    // autoscroll to read.
    assert_eq!(
        gesture.release(Some(&cell)),
        Some(Release::Selection {
            unit: CellUnit::Cell
        })
    );
    assert_eq!(gesture.pointer(), None);
    assert_eq!(gesture.held_unit(), None);
    Ok(())
}

#[test]
fn test_mouse_gesture_release_tells_a_click_from_a_drag() -> Result<()> {
    // -- Setup & Fixtures: a press that never moves, and one that drags away.
    let cell = hit(0, 2, 4);
    let far = hit(0, 5, 9);
    let start = Instant::now();

    // -- Exec & Check: a release on the press's own cell with no motion is a click
    // on the entry the press found (Q10).
    let mut click = MouseGesture::default();
    click.press(&cell, start, pointer(4, 2));
    assert_eq!(
        click.release(Some(&cell)),
        Some(Release::Click { entry: 0 })
    );
    assert_eq!(click.release(Some(&cell)), None, "the gesture is over");

    // -- Exec & Check: a release off the press's cell is a drag, even without a
    // motion event in between.
    let mut moved = MouseGesture::default();
    moved.press(&cell, start, pointer(4, 2));
    assert_eq!(
        moved.release(Some(&far)),
        Some(Release::Selection {
            unit: CellUnit::Cell
        })
    );

    // -- Exec & Check: a drag event marks the motion, so a release back on the
    // press's cell still ends a drag.
    let mut dragged = MouseGesture::default();
    dragged.press(&cell, start, pointer(4, 2));
    assert_eq!(
        dragged.drag(pointer(9, 5), Some(&far)),
        Some(CellUnit::Cell)
    );
    assert_eq!(
        dragged.release(Some(&cell)),
        Some(Release::Selection {
            unit: CellUnit::Cell
        })
    );
    Ok(())
}

#[test]
fn test_mouse_gesture_a_stationary_multi_click_release_keeps_its_unit() -> Result<()> {
    // -- Setup & Fixtures: one cell pressed two and three times inside the window,
    // each gesture released on the cell it pressed (Q23).
    let cell = hit(0, 2, 4);
    let start = Instant::now();

    // -- Exec & Check: a double click's release finalizes the word the press
    // selected, so it reads as a selection and not as a click on the entry (Q1).
    let mut double = MouseGesture::default();
    double.press(&cell, start, pointer(4, 2));
    double.press(&cell, start + Duration::from_millis(40), pointer(4, 2));
    assert_eq!(
        double.release(Some(&cell)),
        Some(Release::Selection {
            unit: CellUnit::Word
        })
    );

    // -- Exec & Check: a triple click's release finalizes the whole row.
    let mut triple = MouseGesture::default();
    triple.press(&cell, start, pointer(4, 2));
    triple.press(&cell, start + Duration::from_millis(40), pointer(4, 2));
    triple.press(&cell, start + Duration::from_millis(80), pointer(4, 2));
    assert_eq!(
        triple.release(Some(&cell)),
        Some(Release::Selection {
            unit: CellUnit::Row
        })
    );

    // -- Exec & Check: the single press is still the click, so the rail keeps its
    // toggle on a single click alone (Q10).
    let mut single = MouseGesture::default();
    single.press(&cell, start, pointer(4, 2));
    assert_eq!(
        single.release(Some(&cell)),
        Some(Release::Click { entry: 0 })
    );
    Ok(())
}

#[test]
fn test_mouse_gesture_a_continued_press_retracts_the_rail_toggle_once() -> Result<()> {
    // -- Setup & Fixtures: a click on a thinking row whose release toggled the rail.
    let cell = hit(0, 2, 4);
    let far = hit(0, 5, 9);
    let start = Instant::now();
    let mut gesture = MouseGesture::default();
    gesture.press(&cell, start, pointer(4, 2));
    assert_eq!(
        gesture.release(Some(&cell)),
        Some(Release::Click { entry: 0 })
    );
    gesture.note_rail_toggle(0);

    // -- Exec & Check: the press that continues the streak asks for the toggle back,
    // and only once (Q23).
    assert_eq!(
        gesture.press(&cell, start + Duration::from_millis(40), pointer(4, 2)),
        CellUnit::Word
    );
    assert_eq!(gesture.take_rail_retraction(), Some(0));
    assert_eq!(
        gesture.take_rail_retraction(),
        None,
        "the retraction is taken once"
    );

    // -- Exec & Check: a third press continues a streak that toggled nothing, so it
    // retracts nothing.
    assert_eq!(
        gesture.release(Some(&cell)),
        Some(Release::Selection {
            unit: CellUnit::Word
        })
    );
    assert_eq!(
        gesture.press(&cell, start + Duration::from_millis(80), pointer(4, 2)),
        CellUnit::Row
    );
    assert_eq!(gesture.take_rail_retraction(), None);

    // -- Exec & Check: a press on another cell starts the streak over and retracts
    // nothing.
    let mut other = MouseGesture::default();
    other.press(&cell, start, pointer(4, 2));
    other.release(Some(&cell));
    other.note_rail_toggle(0);
    assert_eq!(
        other.press(&far, start + Duration::from_millis(40), pointer(9, 5)),
        CellUnit::Cell
    );
    assert_eq!(
        other.take_rail_retraction(),
        None,
        "a fresh click retracts nothing"
    );

    // -- Exec & Check: a press past the window starts over too and drops the flag
    // with the streak (Q12).
    let mut late = MouseGesture::default();
    late.press(&cell, start, pointer(4, 2));
    late.release(Some(&cell));
    late.note_rail_toggle(0);
    assert_eq!(
        late.press(&cell, start + Duration::from_millis(400), pointer(4, 2)),
        CellUnit::Cell
    );
    assert_eq!(late.take_rail_retraction(), None);

    // -- Exec & Check: a cleared gesture drops the flag with the streak (Q14), and a
    // toggle noted with no streak to hold it is inert.
    let mut cleared = MouseGesture::default();
    cleared.press(&cell, start, pointer(4, 2));
    cleared.release(Some(&cell));
    cleared.note_rail_toggle(0);
    cleared.clear();
    assert_eq!(
        cleared.press(&cell, start + Duration::from_millis(40), pointer(4, 2)),
        CellUnit::Cell
    );
    assert_eq!(cleared.take_rail_retraction(), None);

    let mut unstaked = MouseGesture::default();
    unstaked.note_rail_toggle(0);
    unstaked.press(&cell, start, pointer(4, 2));
    assert_eq!(unstaked.take_rail_retraction(), None);
    Ok(())
}

#[test]
fn test_mouse_gesture_clear_drops_the_gesture_and_the_streak() -> Result<()> {
    // -- Setup & Fixtures: a pressed cell, then the gesture cleared (Q14).
    let mut gesture = MouseGesture::default();
    let cell = hit(0, 2, 4);
    let start = Instant::now();
    gesture.press(&cell, start, pointer(4, 2));
    gesture.clear();

    // -- Exec & Check: no drag extends, no release ends anything, and no pointer is
    // left to autoscroll from.
    assert_eq!(gesture.drag(pointer(4, 2), Some(&cell)), None);
    assert_eq!(gesture.release(Some(&cell)), None);
    assert_eq!(gesture.pointer(), None);

    // -- Exec & Check: the streak is gone with it, so the next press is a fresh click.
    assert_eq!(gesture.press(&cell, start, pointer(4, 2)), CellUnit::Cell);
    Ok(())
}

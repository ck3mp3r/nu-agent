use crate::tty_loop::paint::display_width;
use crate::tty_loop::selector::{SelectorKind, SelectorModel, SelectorOption};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::{view_composer_frame, view_gate, view_selector, view_status};

use super::support::{
    NOW, WIDE, bands, colored, composer, framed, ink_of, inks, inner, paint, theme,
};

use super::super::support::plain;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the gate paints, THEN its cells SHALL be the input frame's rows with ONE
/// inner row of decision keys between them: the frame is the composer's own, and
/// the keys are the card's only content. No envelope, no question row and no
/// preview stands inside it — the ask's data is the transcript's.
#[test]
fn test_view_gate_paints_the_frame_with_one_keys_row() -> Result<()> {
    // -- Setup & Fixtures
    let controls = "[a] allow once  [A] allow always  [d] deny";

    // -- Exec
    let block = view_gate(WIDE, &paint());

    // -- Check
    assert_eq!(
        block,
        framed(usize::from(WIDE), &[inner(controls, usize::from(WIDE))]),
        "the card is the frame's rows and the keys row between them"
    );
    assert_eq!(
        block.lines().count(),
        3,
        "the card takes the frame's two rules and one inner row"
    );
    Ok(())
}

/// WHEN the frame is wide enough for the keys row whole, THEN the row SHALL carry every key
/// and the fill past it SHALL still be the frame's own: the clip changes no byte above its
/// own width.
#[test]
fn test_view_gate_keeps_the_keys_row_whole_when_it_fits() -> Result<()> {
    // -- Setup & Fixtures: 44 columns leave the keys row the 42 cells it takes, 46 two more.
    let controls = "[a] allow once  [A] allow always  [d] deny";
    let fits = 44u16;
    let wider = 46u16;

    // -- Exec
    let block = view_gate(fits, &paint());
    let padded = view_gate(wider, &paint());

    // -- Check
    assert_eq!(
        block,
        framed(usize::from(fits), &[inner(controls, usize::from(fits))]),
        "the keys row fills the frame's inside exactly"
    );
    assert_eq!(
        padded,
        framed(usize::from(wider), &[format!("{controls}  ")]),
        "the cells past the keys are the frame's own fill"
    );
    Ok(())
}

/// WHEN the card paints with colours on, THEN every cell of it SHALL carry the
/// pane's base background, and only the frame and the keys SHALL wear an ink of
/// their own: the frame wears the focus ink the composer's frame wears, the keys run,
/// and the sentences are the pane's body ink.
#[test]
fn test_view_gate_paints_its_cells_over_the_pane_base() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let block = view_gate(WIDE, &colored());
    let rows: Vec<&str> = block.lines().collect();

    // -- Check
    for row in &rows {
        let runs = bands(row);
        assert!(
            !runs.is_empty(),
            "every cell of the card paints a background: {row:?}"
        );
        assert_eq!(
            runs,
            vec![ink_of(theme.base); runs.len()],
            "every cell of the card sits on the pane's base: {row:?}"
        );
        assert_eq!(
            display_width(&plain(row)),
            usize::from(WIDE),
            "a frame row is exactly the pane's width: {row:?}"
        );
    }
    let keys = rows.get(1).copied().ok_or("the keys row")?;
    let body = ink_of(theme.text);
    let worn = inks(keys);
    let own: Vec<&String> = worn.iter().filter(|run| **run != body).collect();
    assert_eq!(
        own,
        vec![
            &ink_of(theme.focus),
            &ink_of(theme.running),
            &ink_of(theme.running),
            &ink_of(theme.running),
            &ink_of(theme.focus),
        ],
        "the sides take the frame's ink, the three keys run, and the sentences carry the body \
         ink: {keys:?}"
    );
    Ok(())
}

/// WHEN the same state paints twice, THEN the bytes are identical: no clock, no
/// terminal and no counter reaches a view.
#[test]
fn test_view_paints_the_same_bytes_for_the_same_state() -> Result<()> {
    // -- Setup & Fixtures
    let model = composer("hello");
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));
    let selector = SelectorModel::new(SelectorKind::Model, vec![SelectorOption::row("a", "b")]);

    // -- Exec
    let first = (
        view_composer_frame(model.composer(), WIDE, &paint()),
        view_status(&status, None, WIDE, &paint()),
        view_selector(&selector, &status, WIDE, &paint(), NOW),
    );
    let second = (
        view_composer_frame(model.composer(), WIDE, &paint()),
        view_status(&status, None, WIDE, &paint()),
        view_selector(&selector, &status, WIDE, &paint(), NOW),
    );

    // -- Check
    assert_eq!(first, second, "the same state paints the same bytes");
    Ok(())
}

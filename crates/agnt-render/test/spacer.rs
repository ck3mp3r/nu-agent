use crate::transcript::spacer::Spacer;

/// A bare spacer is a row of the pane's own: no lane, no head, no surface, and no
/// word.
#[test]
fn test_spacer_row_bare_is_the_pane_row() {
    // -- Setup & Fixtures
    let spacer = Spacer::bare();

    // -- Exec
    let row = spacer.row();

    // -- Check
    assert_eq!(row.lane, None);
    assert_eq!(row.head.text(), "");
    assert_eq!(row.line.surface, None);
    assert!(row.line.spans.is_empty());
}

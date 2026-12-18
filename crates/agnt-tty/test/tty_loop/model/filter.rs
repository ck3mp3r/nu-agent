//! The palette's filter: the subsequence contract every row is matched by.

use crate::tty_loop::selector::fuzzy_matches;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the query is empty or a case-insensitive subsequence, THEN the row
/// matches; WHEN it is out of order, THEN it does not.
#[test]
fn test_fuzzy_contract() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("", "anything", true),
        ("mdl", "/models", true),
        ("MDL", "/models", true),
        ("mdlx", "/models", false),
        ("xx", "/models", false),
    ];

    // -- Exec & Check
    for (query, candidate, expected) in cases {
        assert_eq!(
            fuzzy_matches(query, candidate),
            expected,
            "{query:?} against {candidate:?}"
        );
    }
    Ok(())
}

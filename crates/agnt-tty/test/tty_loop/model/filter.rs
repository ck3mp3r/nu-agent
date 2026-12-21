//! The palette's filter: the subsequence contract every row is matched by.

use crate::tty_loop::selector::{SelectorKind, SelectorModel, SelectorOption};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the query is empty or a case-insensitive subsequence, THEN the row
/// matches; WHEN it is out of order, THEN it does not.
#[test]
fn test_selector_filter_matches_a_case_insensitive_subsequence() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Launcher,
        vec![
            SelectorOption::row("/models", ""),
            SelectorOption::row("/theme", ""),
        ],
    );

    // -- Exec & Check
    for (query, expected) in [
        ("", vec!["/models", "/theme"]),
        ("mdl", vec!["/models"]),
        ("MDL", vec!["/models"]),
        ("mdlx", vec![]),
        ("xx", vec![]),
    ] {
        selector.set_query(query);
        assert_eq!(
            selector
                .filtered()
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            expected,
            "{query:?} against the row labels"
        );
    }
    Ok(())
}

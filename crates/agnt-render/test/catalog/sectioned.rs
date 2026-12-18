use crate::catalog::{SectionRow, section_head_count, sectioned};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One option of a walk: its value and the section key it carries.
struct Entry {
    value: String,
    section: Option<String>,
}

fn option(value: &str, section: Option<&str>) -> Entry {
    Entry {
        value: value.to_string(),
        section: section.map(str::to_string),
    }
}

fn walk(options: &[Entry], selection: usize) -> (Vec<String>, Option<usize>, Option<usize>) {
    let walked = sectioned(
        options,
        selection,
        |option| option.section.as_deref(),
        |option| option.section.clone().unwrap_or_default(),
        |option| option,
    );
    let rows = walked
        .rows
        .iter()
        .map(|row| match row {
            SectionRow::Head(label) => format!("# {label}"),
            SectionRow::Row(option) => option.value.clone(),
        })
        .collect();
    (rows, walked.selected, walked.first_row)
}

// endregion: --- Fixtures

/// WHEN the options cross a section boundary, THEN one head opens every contiguous
/// run of the same key, and the selection index counts the heads the walk inserted.
#[test]
fn test_catalog_sectioned_inserts_one_head_per_run() -> Result<()> {
    // -- Setup & Fixtures
    let options = [
        option("a", Some("one")),
        option("b", Some("one")),
        option("c", Some("two")),
    ];

    // -- Exec
    let (rows, selected, first_row) = walk(&options, 2);

    // -- Check
    assert_eq!(rows, vec!["# one", "a", "b", "# two", "c"]);
    assert_eq!(selected, Some(4), "the third option is the fifth row");
    assert_eq!(first_row, Some(1), "the first data row sits under its head");
    Ok(())
}

/// WHEN an option belongs to no section, THEN it opens no head and the rows stay a
/// flat list.
#[test]
fn test_catalog_sectioned_leaves_a_flat_pool_headless() -> Result<()> {
    // -- Setup & Fixtures
    let options = [option("a", None), option("b", None)];

    // -- Exec
    let (rows, selected, first_row) = walk(&options, 1);

    // -- Check
    assert_eq!(rows, vec!["a", "b"]);
    assert_eq!(selected, Some(1));
    assert_eq!(first_row, Some(0));
    Ok(())
}

/// WHEN a query leaves one row of a later section, THEN that section's head stays
/// and the filtered-out section takes its head with it: the walk reads the options it
/// is handed, never the pool it came from.
#[test]
fn test_catalog_sectioned_reads_the_rows_it_is_handed() -> Result<()> {
    // -- Setup & Fixtures
    let options = [option("c", Some("two"))];

    // -- Exec
    let (rows, _, _) = walk(&options, 0);
    let heads = section_head_count(&options, |option| option.section.as_deref());

    // -- Check
    assert_eq!(rows, vec!["# two", "c"]);
    assert_eq!(heads, 1, "the count names the one head the walk emits");
    Ok(())
}

/// WHEN an option carries no section after rows that did, THEN no head opens it: a
/// head is a section's, and a row of none is not one.
#[test]
fn test_catalog_sectioned_opens_no_head_for_a_sectionless_row() -> Result<()> {
    // -- Setup & Fixtures
    let options = [
        option("a", Some("one")),
        option("b", None),
        option("c", None),
    ];

    // -- Exec
    let (rows, _, _) = walk(&options, 0);
    let heads = section_head_count(&options, |option| option.section.as_deref());

    // -- Check
    assert_eq!(rows, vec!["# one", "a", "b", "c"]);
    assert_eq!(heads, 1);
    Ok(())
}

/// WHEN an out-of-range selection is walked, THEN the walk reports no selection and
/// the caller's fallback is the first data row.
#[test]
fn test_catalog_sectioned_reports_no_selection_past_the_options() -> Result<()> {
    // -- Setup & Fixtures
    let options = [option("a", Some("one")), option("b", Some("two"))];

    // -- Exec
    let (rows, selected, first_row) = walk(&options, 9);

    // -- Check
    assert_eq!(rows.len(), 4);
    assert_eq!(selected, None);
    assert_eq!(first_row, Some(1), "the first data row is the fallback");
    Ok(())
}

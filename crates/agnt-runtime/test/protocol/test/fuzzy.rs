use super::*;

/// WHEN a query is tested against a candidate, THE matcher SHALL answer true
/// only when every char of the query appears in the candidate in order: an empty
/// query matches every candidate, and out-of-order or absent chars match none.
#[test]
fn test_protocol_fuzzy_matches_reads_the_query_as_a_subsequence() -> Result<()> {
    // -- Setup & Fixtures
    let candidate = "compact";

    // -- Exec & Check: an empty query matches every candidate.
    assert!(fuzzy_matches("", candidate), "an empty query keeps the row");
    assert!(fuzzy_matches("", ""), "even an empty candidate");

    // -- Exec & Check: a query whose chars sit in order matches, contiguous or
    // not.
    assert!(
        fuzzy_matches(candidate, candidate),
        "the whole label matches"
    );
    assert!(fuzzy_matches("cpt", candidate), "c, p, t sit in order");
    assert!(fuzzy_matches("mp", candidate), "m then p sit in order");

    // -- Exec & Check: out-of-order chars, a char the candidate lacks, and a
    // query longer than the candidate match nothing.
    assert!(!fuzzy_matches("tc", candidate), "t comes after the last c");
    assert!(!fuzzy_matches("cx", candidate), "the candidate holds no x");
    assert!(
        !fuzzy_matches("compactt", candidate),
        "the candidate runs out before the query does"
    );
    Ok(())
}

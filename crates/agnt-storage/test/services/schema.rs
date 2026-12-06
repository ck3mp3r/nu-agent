use super::*;

/// M7 is the schema this build migrates a database to.
#[tokio::test]
async fn test_services_migration_migrates_to_m7() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let version = version(&fixture.storage).await?;

    // -- Check
    assert_eq!(version, 7, "a fresh database migrates to M7");
    Ok(())
}

/// M1's tables survive, M2's three tables are added, M3-M4 add the
/// transcript, M5 adds the completion records, and M6 the call gates. M7 adds a
/// column to a table M2 made: no table of its own.
#[tokio::test]
async fn test_services_migration_holds_the_baseline_and_the_fact_tables() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let tables = tables(&fixture.storage).await?;

    // -- Check
    assert_eq!(
        tables,
        [
            "_sqlx_migrations",
            "a2a_tasks",
            "call_gates",
            "entry_turns",
            "files",
            "logs",
            "sessions",
            "tool_calls",
            "transcript",
            "turns"
        ],
        "the baseline and the fact tables coexist"
    );
    Ok(())
}

/// Every M2 column is NOT NULL: an unknown fact is a missing row, never a NULL.
/// The one exception is the failure classification M7 added, which a call that
/// succeeded and a row written before the column both leave absent.
#[tokio::test]
async fn test_services_migration_no_fact_column_is_nullable() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;
    let mut nullable = Vec::new();

    // -- Exec
    for table in ["turns", "entry_turns", "tool_calls", "call_gates"] {
        for (column, not_null) in columns(&fixture.storage, table).await? {
            if !not_null {
                nullable.push(format!("{table}.{column}"));
            }
        }
    }

    // -- Check
    assert_eq!(
        nullable,
        ["tool_calls.error_kind"],
        "only the failure classification is nullable; nullable: {nullable:?}"
    );
    Ok(())
}

/// The call status is checked against the three outcomes the host settles.
#[tokio::test]
async fn test_services_migration_tool_status_is_checked() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let ddl = table_sql(&fixture.storage, "tool_calls").await?;

    // -- Check
    assert!(
        ddl.contains("CHECK"),
        "the status SHALL be constrained, got: {ddl}"
    );
    for status in ["success", "failed", "cancelled"] {
        assert!(
            ddl.contains(status),
            "the constraint SHALL name {status}, got: {ddl}"
        );
    }
    Ok(())
}

/// A gate row's edge references the turn it was written under.
#[tokio::test]
async fn test_services_migration_call_gate_edge_references_turns() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let ddl = table_sql(&fixture.storage, "call_gates").await?;

    // -- Check
    assert!(
        ddl.contains("REFERENCES turns"),
        "the edge SHALL reference turns, got: {ddl}"
    );
    assert!(
        ddl.contains("PRIMARY KEY (session_id, call)"),
        "one narration SHALL hold one call, got: {ddl}"
    );
    Ok(())
}

/// The entry edge references the turn it was written under.
#[tokio::test]
async fn test_services_migration_entry_edge_references_turns() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let ddl = table_sql(&fixture.storage, "entry_turns").await?;

    // -- Check
    assert!(
        ddl.contains("REFERENCES turns"),
        "the edge SHALL reference turns, got: {ddl}"
    );
    Ok(())
}

/// The transcript is keyed by the identity a row derives, and one row holds one
/// position of one session.
#[tokio::test]
async fn test_services_migration_transcript_is_keyed_by_its_derived_id() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let ddl = table_sql(&fixture.storage, "transcript").await?;

    // -- Check
    assert!(
        ddl.contains("id TEXT PRIMARY KEY"),
        "the derived id SHALL be the key, got: {ddl}"
    );
    assert!(
        ddl.contains("UNIQUE (session_id, row_seq)"),
        "one row SHALL hold one position of one session, got: {ddl}"
    );
    for kind in [
        "user",
        "assistant",
        "system",
        "tool",
        "compaction",
        "media",
        "reasoning",
        "opaque",
    ] {
        assert!(
            ddl.contains(kind),
            "the kind constraint SHALL name {kind}, got: {ddl}"
        );
    }
    Ok(())
}

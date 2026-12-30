use sqlx::AssertSqlSafe;
use sqlx::raw_sql;
use tempfile::TempDir;

use super::*;

/// M9 is the schema this build migrates a database to.
#[tokio::test]
async fn test_services_migration_migrates_to_m9() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let version = version(&fixture.storage).await?;

    // -- Check
    assert_eq!(version, 9, "a fresh database migrates to M9");
    Ok(())
}

/// M1's tables survive, M2's three tables are added, M3-M4 add the
/// transcript, M5 adds the completion records, M6 the call gates. M7 adds a
/// column to a table M2 made, M8 one to the transcript, and M9 rebuilds the
/// transcript without its dead columns: none of them adds a table of its own.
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

/// The transcript keeps the failure classification beside the disposition it
/// belongs to, so a reload replays the kind the call settled with instead of the
/// fallback. The column is nullable: a success states none, and a row written
/// before it existed carries none.
#[tokio::test]
async fn test_services_migration_transcript_keeps_the_failure_classification() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let stored = columns(&fixture.storage, "transcript").await?;

    // -- Check
    let kind = stored
        .iter()
        .find(|(column, _)| column == "tool_error_kind");
    assert_eq!(
        kind.map(|(_, not_null)| *not_null),
        Some(false),
        "the classification SHALL be a nullable transcript column: {stored:?}"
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
        "reasoning",
    ] {
        assert!(
            ddl.contains(kind),
            "the kind constraint SHALL name {kind}, got: {ddl}"
        );
    }
    for dead in ["media", "opaque"] {
        assert!(
            !ddl.contains(dead),
            "the kind constraint SHALL admit no {dead} row, got: {ddl}"
        );
    }
    Ok(())
}

/// The transcript holds the columns a current row kind writes, and no other: a
/// kind's dead columns are not kept for a row no build produces.
#[tokio::test]
async fn test_services_migration_transcript_holds_only_the_columns_a_row_kind_writes() -> Result<()>
{
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;

    // -- Exec
    let stored: Vec<String> = columns(&fixture.storage, "transcript")
        .await?
        .into_iter()
        .map(|(column, _)| column)
        .collect();

    // -- Check
    assert_eq!(
        stored,
        [
            "id",
            "session_id",
            "row_seq",
            "turn_seq",
            "kind",
            "content",
            "tool_call_id",
            "tool_name",
            "tool_executed_name",
            "tool_arguments",
            "tool_result",
            "tool_success",
            "tool_status",
            "tool_error_kind",
            "stamp_millis",
            "stamp_model",
            "stamp_agent",
            "reasoning_redacted",
        ],
        "the transcript SHALL hold only the columns a row kind writes: {stored:?}"
    );
    Ok(())
}

/// A store written before the rebuild may hold a row of a kind no build writes.
/// The rebuild drops it instead of refusing the store: no build can read such a
/// row back, and a refusal would leave every other session of the database
/// unopenable, so the dead row leaves and the rows a kind still writes keep
/// their position and their payload.
#[tokio::test]
async fn test_services_migration_transcript_drops_a_row_of_a_kind_no_build_writes() -> Result<()> {
    // -- Setup & Fixtures: the transcript table as migrations 3, 4 and 8 left it,
    // holding one row of each dead kind beside the rows a kind still writes.
    let dir = TempDir::new()?;
    let pool = open_pool(dir.path().join("sessions.db")).await?;
    for name in [
        "3_transcript.sql",
        "4_transcript_rebuild.sql",
        "8_transcript_tool_error_kind.sql",
    ] {
        raw_sql(AssertSqlSafe(migration_sql(name)?))
            .execute(&pool)
            .await?;
    }
    raw_sql(
        "INSERT INTO transcript (id, session_id, row_seq, kind, content, tool_call_id, tool_name, tool_error_kind) VALUES
            ('a', 'session-legacy', 0, 'user', 'a kept prompt', NULL, NULL, NULL),
            ('b', 'session-legacy', 1, 'media', '', NULL, NULL, NULL),
            ('c', 'session-legacy', 2, 'tool', '', 'call-1', 'read', 'timeout'),
            ('d', 'session-legacy', 3, 'opaque', '', NULL, NULL, NULL)",
    )
    .execute(&pool)
    .await?;

    // -- Exec
    raw_sql(AssertSqlSafe(migration_sql(
        "9_transcript_dead_columns.sql",
    )?))
    .execute(&pool)
    .await?;

    // -- Check
    let kept: Vec<(i64, String, Option<String>)> =
        sqlx::query_as("SELECT row_seq, kind, tool_error_kind FROM transcript ORDER BY row_seq")
            .fetch_all(&pool)
            .await?;
    pool.close().await;
    assert_eq!(
        kept,
        [
            (0, "user".to_owned(), None),
            (2, "tool".to_owned(), Some("timeout".to_owned())),
        ],
        "the dead rows SHALL leave and the live rows SHALL keep their position and payload: {kept:?}"
    );
    Ok(())
}

// region:    --- Support

/// The text of one migration file this build embeds.
fn migration_sql(name: &str) -> Result<String> {
    let path = format!("{}/migrations/{name}", env!("CARGO_MANIFEST_DIR"));
    Ok(std::fs::read_to_string(path)?)
}

/// A pool over the database at `path`, created when it is missing.
async fn open_pool(path: impl AsRef<std::path::Path>) -> sqlx::Result<SqlitePool> {
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true);
    SqlitePool::connect_with(options).await
}

// endregion: --- Support

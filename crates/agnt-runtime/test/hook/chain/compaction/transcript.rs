//! The sweep and the undo write the store's transcript rows.
//!
//! Both rewrite the session's conversation without a turn, so the writer runs
//! with them: the rows a reload reads back are the conversation that now is.

use super::super::*;

use crate::conversation::compaction::undo;
use crate::session::{CachedMemory, RigStoreConfig, StoreType};
use agnt_storage::{RigAdapter, TranscriptRecord, TranscriptRow};

/// WHEN a sweep and an undo rewrite the session's conversation, THEN the store's
/// transcript rows SHALL be the rewritten conversation's, not the one they
/// replaced.
#[tokio::test]
async fn test_hook_chain_compaction_writes_the_store_transcript_rows() -> Result<()> {
    // -- Setup & Fixtures: a database on disk, so the rows outlive the handle
    let temp_dir = TempDir::new().map_err(|_| "should create temp dir")?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let memory = Arc::new(CachedMemory::new(rig.clone()));
    let bus = Bus::default();
    let compaction = NuCompactor::new(
        MockCompletionModel::from_stream_turns([[
            MockStreamEvent::Text("summary".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ]])
        .erase(),
        bus.clone(),
        // Keeps only the newest message, so the fixture's first entry is swept.
        rig_memory::CompactionSettings {
            keep_recent_tokens: 1,
            ..rig_memory::CompactionSettings::default()
        },
        test_model_spec(),
    );
    let meter = crate::hook::AnchorMeter::default();
    let model = MockCompletionModel::text("summary").erase();
    let store = memory
        .rig_store("conv-1")
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, "conv-1")?;
    conversation.extend([
        Message::user("turn one"),
        Message::assistant("turn one reply"),
    ]);
    rig_memory::save(&*store, "conv-1", &mut conversation)?;

    // -- Exec: the sweep splices its summary in, and the rows follow it
    let swept = CompactionPath::new(
        memory.as_ref(),
        &compaction,
        &meter,
        &Default::default(),
        &model,
    )
    .run(
        "conv-1",
        CompactionSource::Manual,
        bus.stream(),
        bus.narration(),
        bus.lifecycle(),
    )
    .await;
    let swept_rows = rows(&rig)?;

    // -- Check: the swept entry's row is gone, and the summary's row is kept
    assert!(
        swept.is_some(),
        "the fixture's settings summarize the entry"
    );
    assert!(
        swept_rows
            .iter()
            .any(|row| matches!(row.row(), TranscriptRow::Compaction { .. })),
        "the sweep's rows carry its summary: {swept_rows:?}"
    );
    assert!(
        !swept_rows.iter().any(
            |row| matches!(row.row(), TranscriptRow::User { content, .. } if content == "turn one")
        ),
        "the swept entry's row is gone: {swept_rows:?}"
    );

    // -- Exec: the undo puts the entries back, and the rows follow again
    undo::uncompact(
        "conv-1",
        &memory,
        CompactionSource::Manual,
        bus.stream(),
        bus.narration(),
        bus.lifecycle(),
    )
    .await
    .map_err(|e| format!("the undo should run: {e}"))?;
    let undone_rows = rows(&rig)?;

    // -- Check: the restored conversation is the rows'
    assert!(
        undone_rows.iter().any(
            |row| matches!(row.row(), TranscriptRow::User { content, .. } if content == "turn one")
        ),
        "the undo's rows are the restored conversation's: {undone_rows:?}"
    );
    Ok(())
}

// -- Test Support

/// The store's transcript rows of `conv-1`.
fn rows(rig: &RigStoreConfig) -> Result<Vec<TranscriptRecord>> {
    Ok(RigAdapter::new(rig.facts_blocking()?, "conv-1").transcript()?)
}

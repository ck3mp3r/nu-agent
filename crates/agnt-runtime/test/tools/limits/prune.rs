//! Prune tests for `prune_spill_files`: forged spill filenames carry the
//! embedded timestamps, so the tests inject the clock through the filename
//! grammar and the directory through `tempfile`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{SPILL_GRACE_SECS, SPILL_MAX_AGE_SECS, SPILL_MAX_FILES, prune_spill_files};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn test_tools_limits_prune_spill_files_deletes_file_past_max_age() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let now = SystemTime::now();
    let old = forged_spill(now, SPILL_MAX_AGE_SECS + 600, 1);
    let recent = forged_spill(now, 300, 2);
    std::fs::write(dir.path().join(&old), "x")?;
    std::fs::write(dir.path().join(&recent), "x")?;

    // -- Exec
    prune_spill_files(dir.path(), now);

    // -- Check
    assert!(
        !dir.path().join(&old).exists(),
        "a spill older than SPILL_MAX_AGE_SECS must be deleted"
    );
    assert!(
        dir.path().join(&recent).exists(),
        "a recent spill must survive an age-cap prune"
    );
    Ok(())
}

#[test]
fn test_tools_limits_prune_spill_files_count_cap_deletes_oldest_first() -> Result<()> {
    // -- Setup & Fixtures
    // SPILL_MAX_FILES + 3 files, all past the grace floor but inside the age
    // cap, at distinct ages so identity survives the deletion check. Age grows
    // with idx, so the highest idx is the oldest and idx 0 the newest.
    let dir = tempfile::tempdir()?;
    let now = SystemTime::now();
    let total = SPILL_MAX_FILES + 3;
    let names: Vec<String> = (0..total as u32)
        .map(|idx| forged_spill(now, 7_200 + idx as u64 * 60, idx + 1))
        .collect();
    for name in &names {
        std::fs::write(dir.path().join(name), "x")?;
    }

    // -- Exec
    prune_spill_files(dir.path(), now);

    // -- Check
    // The count cap is exceeded by 3, so the 3 oldest files go and the
    // remaining SPILL_MAX_FILES stay. The oldest files carry the highest idx.
    for (idx, name) in names.iter().enumerate() {
        let gone = idx >= total - 3;
        assert_eq!(
            dir.path().join(name).exists(),
            !gone,
            "spill {idx} of {total} {} be deleted",
            if gone { "must" } else { "must not" }
        );
    }
    Ok(())
}

#[test]
fn test_tools_limits_prune_spill_files_grace_floor_protects_young_spills() -> Result<()> {
    // -- Setup & Fixtures
    // Beyond the count cap, every file is inside the grace window: the count
    // cap must not delete any of them; the excess waits for a later run.
    let dir = tempfile::tempdir()?;
    let now = SystemTime::now();
    let total = SPILL_MAX_FILES + 2;
    for idx in 0..total as u32 {
        let name = forged_spill(now, 600, idx + 1);
        std::fs::write(dir.path().join(name), "x")?;
    }

    // -- Exec
    prune_spill_files(dir.path(), now);

    // -- Check
    let remaining = std::fs::read_dir(dir.path())?.count();
    assert_eq!(
        remaining, total,
        "a count-cap deletion must not touch a file inside the {SPILL_GRACE_SECS}s grace floor"
    );
    Ok(())
}

#[test]
fn test_tools_limits_prune_spill_files_count_cap_stops_at_grace_floor() -> Result<()> {
    // -- Setup & Fixtures
    // SPILL_MAX_FILES + 2: the excess can only come down by deleting old
    // files; the young files inside the grace window must survive untouched.
    let dir = tempfile::tempdir()?;
    let now = SystemTime::now();
    let old_count = SPILL_MAX_FILES - 1;
    let young_count = 3;
    let mut old_names = Vec::new();
    for idx in 0..old_count as u32 {
        let name = forged_spill(now, 7_200 + idx as u64 * 60, idx + 1);
        std::fs::write(dir.path().join(&name), "x")?;
        old_names.push(name);
    }
    let mut young_names = Vec::new();
    for idx in 0..young_count {
        let name = forged_spill(now, 600, idx + 1);
        std::fs::write(dir.path().join(&name), "x")?;
        young_names.push(name);
    }
    // Total = 63 old + 3 young = SPILL_MAX_FILES + 2, so the excess is 2.
    // Age grows with idx, so the 2 oldest old files carry the highest idx.

    // -- Exec
    prune_spill_files(dir.path(), now);

    // -- Check
    for (idx, name) in old_names.iter().enumerate() {
        let gone = idx >= old_count - 2;
        assert_eq!(
            dir.path().join(name).exists(),
            !gone,
            "old spill {idx} of {old_count} {} be deleted",
            if gone { "must" } else { "must not" }
        );
    }
    for name in &young_names {
        assert!(
            dir.path().join(name).exists(),
            "young spills inside the grace floor must survive"
        );
    }
    Ok(())
}

#[test]
fn test_tools_limits_prune_spill_files_leaves_non_spill_files_alone() -> Result<()> {
    // -- Setup & Fixtures
    // Files outside the spill filename grammar must never be touched, even
    // with one real old spill sitting beside them, which must be deleted.
    let dir = tempfile::tempdir()?;
    let now = SystemTime::now();
    let old = forged_spill(now, SPILL_MAX_AGE_SECS + 600, 1);
    let strays = [
        "notes.txt".to_string(),
        "nu-agent-tool-output-abc-def01234.txt".to_string(),
        "nu-agent-tool-output-1796575530812-ABCDEF01.txt".to_string(),
        "nu-agent-tool-output-1796575530812-def0123.txt".to_string(),
        "nu-agent-tool-output-1796575530812-def01234.bin".to_string(),
        "nu-agent-output-1796575530812-def01234.txt".to_string(),
    ];
    for stray in &strays {
        std::fs::write(dir.path().join(stray), "x")?;
    }
    std::fs::write(dir.path().join(&old), "x")?;

    // -- Exec
    prune_spill_files(dir.path(), now);

    // -- Check
    for stray in &strays {
        assert!(
            dir.path().join(stray).exists(),
            "file '{stray}' does not match the spill grammar and must survive"
        );
    }
    assert!(
        !dir.path().join(&old).exists(),
        "the one real old spill must still be deleted"
    );
    Ok(())
}

#[test]
fn test_tools_limits_prune_spill_files_keeps_spills_within_count_cap() -> Result<()> {
    // -- Setup & Fixtures
    // Recent spills at or below the count cap: nothing may be deleted.
    let dir = tempfile::tempdir()?;
    let now = SystemTime::now();
    let total = SPILL_MAX_FILES - 2;
    let names: Vec<String> = (0..total as u32)
        .map(|idx| forged_spill(now, 300, idx + 1))
        .collect();
    for name in &names {
        std::fs::write(dir.path().join(name), "x")?;
    }

    // -- Exec
    prune_spill_files(dir.path(), now);

    // -- Check
    let remaining = std::fs::read_dir(dir.path())?.count();
    assert_eq!(
        remaining, total,
        "recent spills within SPILL_MAX_FILES must survive untouched"
    );
    Ok(())
}

// region:    --- Test Support

/// Forge a spill filename whose embedded timestamp is `age_secs` before `now`,
/// so prune tests control the clock through the filename grammar alone.
fn forged_spill(now: SystemTime, age_secs: u64, idx: u32) -> String {
    let millis = now
        .checked_sub(Duration::from_secs(age_secs))
        .and_then(|stamped| stamped.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_millis() as u64);
    format!("nu-agent-tool-output-{millis}-{idx:08x}.txt")
}

// endregion: --- Test Support

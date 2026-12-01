//! Tests for the instance file sink, the ring beside it, and the off mode.

use std::io::Write;
use std::sync::Arc;

use log::LevelFilter;

use super::ring::{LogRing, RING_CAPACITY};
use super::sink::{FileLogSink, LoggingWriter};
use super::{floor_at_warn, install_process_panic_hook, resolved_level};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// The process's first panic hook
// ---------------------------------------------------------------------------

/// The panic hook the process started with, taken once.
///
/// The suite runs many tests in one process, and a store test's `LogStore::start()`
/// installs the process panic hook too. A hook saved after such a swap carries
/// that wrapper, so restoring it would leave the wrapper installed for good.
static FIRST_PANIC_HOOK: std::sync::OnceLock<Arc<FirstPanicHook>> = std::sync::OnceLock::new();

/// The pinned first hook, taken on the first call.
fn first_panic_hook() -> &'static Arc<FirstPanicHook> {
    FIRST_PANIC_HOOK.get_or_init(|| Arc::new(FirstPanicHook(std::panic::take_hook())))
}

/// The process's first panic hook, installable from a shared handle.
///
/// `set_hook` consumes its box and a hook box is not cloneable, so the pin holds
/// the hook behind an `Arc` and installs a delegating wrapper: what gets restored
/// is always the first hook's behavior, never a hook saved after a concurrent
/// swap.
struct FirstPanicHook(Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static>);

impl FirstPanicHook {
    /// Install the pinned hook as the process's panic hook.
    fn install(self: &Arc<Self>) {
        let pinned = Arc::clone(self);
        std::panic::set_hook(Box::new(move |info| (pinned.0)(info)));
    }
}

#[test]
fn test_logging_sink_writes_to_the_opened_path() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("logs").join("agent-1.log");
    let mut sink = FileLogSink::open(path.clone())?;

    // -- Exec
    sink.write_all(b"first line\n")?;
    sink.flush()?;

    // -- Check
    assert_eq!(sink.path(), path);
    assert_eq!(std::fs::read_to_string(&path)?, "first line\n");
    Ok(())
}

#[test]
fn test_logging_sink_retarget_writes_to_the_new_path() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let derived = temp.path().join("state").join("logs").join("agent-1.log");
    let from_config = temp
        .path()
        .join("from-config")
        .join("logs")
        .join("agent-1.log");
    let mut sink = FileLogSink::open(derived.clone())?;
    sink.write_all(b"pre-load\n")?;
    sink.flush()?;

    // -- Exec
    sink.retarget(from_config.clone());
    sink.write_all(b"post-load\n")?;
    sink.flush()?;

    // -- Check: the pre-load window kept the derived default
    assert_eq!(sink.path(), from_config);
    assert_eq!(std::fs::read_to_string(&derived)?, "pre-load\n");
    assert_eq!(std::fs::read_to_string(&from_config)?, "post-load\n");
    Ok(())
}

#[test]
fn test_logging_sink_retarget_dir_keeps_the_instance_file_name() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let derived = temp.path().join("state").join("logs");
    let from_config = temp.path().join("from-config").join("logs");
    let mut sink = FileLogSink::open(derived.join("agent-alpha-1.log"))?;

    // -- Exec
    sink.retarget_dir(&from_config);
    sink.write_all(b"post-load\n")?;
    sink.flush()?;

    // -- Check: the directory moved, the instance's own name stayed
    assert_eq!(sink.path(), from_config.join("agent-alpha-1.log"));
    assert_eq!(
        std::fs::read_to_string(from_config.join("agent-alpha-1.log"))?,
        "post-load\n"
    );
    Ok(())
}

#[test]
fn test_logging_sink_keeps_the_current_target_when_retarget_fails() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let mut sink = FileLogSink::open(path.clone())?;
    sink.write_all(b"kept\n")?;
    sink.flush()?;
    // A directory where the file should be: opening it fails.
    let blocked = temp.path().join("blocked");
    std::fs::create_dir_all(&blocked)?;

    // -- Exec
    sink.retarget(blocked.clone());
    sink.write_all(b"still here\n")?;
    sink.flush()?;

    // -- Check: the current target stays in use
    assert_eq!(sink.path(), path);
    assert_eq!(std::fs::read_to_string(&path)?, "kept\nstill here\n");
    Ok(())
}

#[test]
fn test_logging_ring_keeps_the_last_capacity_lines() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let ring = LogRing::default();
    for index in 0..RING_CAPACITY + 50 {
        ring.push(&format!("line {index}"));
    }

    // -- Exec: a silenced run's file holds none of the lines, so the ring dumps
    let sink = FileLogSink::open(path.clone())?;
    sink.set_silenced(true);
    ring.flush_into(&sink);

    // -- Check: the oldest 50 lines are gone, the marker closes the dump
    let content = std::fs::read_to_string(&path)?;
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), RING_CAPACITY + 1);
    assert_eq!(lines.first().copied(), Some("line 50"));
    assert_eq!(
        lines.last().copied(),
        Some("---- ring dump (last 500 lines) ----")
    );
    Ok(())
}

#[test]
fn test_logging_ring_flush_writes_nothing_when_empty() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let ring = LogRing::default();

    // -- Exec: even a run that dumps has nothing to dump
    let sink = FileLogSink::open(path.clone())?;
    sink.set_silenced(true);
    ring.flush_into(&sink);

    // -- Check: an empty ring adds no marker line
    assert_eq!(std::fs::read_to_string(&path)?, "");
    Ok(())
}

#[test]
fn test_logging_writer_tees_complete_lines_to_the_sink_and_the_ring() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let sink = FileLogSink::open(path.clone())?;
    let ring = Arc::new(LogRing::default());
    let mut writer = LoggingWriter::new(sink, Arc::clone(&ring));

    // -- Exec: two lines in one write, then one line split across two writes
    writer.write_all(b"first line\nsecond ")?;
    writer.write_all(b"line\n")?;
    writer.flush()?;

    // -- Check: the sink holds the bytes verbatim, the ring whole lines only
    assert_eq!(std::fs::read_to_string(&path)?, "first line\nsecond line\n");
    let dump_path = temp.path().join("dump.log");
    let dump_sink = FileLogSink::open(dump_path.clone())?;
    dump_sink.set_silenced(true);
    ring.flush_into(&dump_sink);
    assert_eq!(
        std::fs::read_to_string(&dump_path)?,
        "first line\nsecond line\n---- ring dump (last 2 lines) ----\n"
    );
    Ok(())
}

/// WHEN an audible run's file took every line, THEN the run-end dump SHALL append
/// nothing: the file already holds each line once, written live.
#[test]
fn test_logging_ring_flush_appends_nothing_to_an_audible_file() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let sink = FileLogSink::open(path.clone())?;
    let ring = Arc::new(LogRing::default());
    let mut writer = LoggingWriter::new(sink.clone(), Arc::clone(&ring));
    writer.write_all(b"first line\nsecond line\n")?;
    writer.flush()?;

    // -- Exec: the run ends
    ring.flush_into(&sink);

    // -- Check: each line once, no dump block
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "first line\nsecond line\n",
        "an audible file carries each line once"
    );
    assert!(
        !sink.needs_ring_dump(),
        "an audible file that took every line needs no dump"
    );
    Ok(())
}

/// WHEN a write cannot reach the file, THEN the sink SHALL ask for the run-end
/// dump, and the ring SHALL hold the line the file refused.
///
/// Only Linux carries an always-full device: `/dev/full` opens like a file and
/// refuses every write, which is the one target that drives this branch. No
/// portable target refuses a write after its open succeeds and keeps a fallback
/// notice unset, so this test exists where the device does and nowhere else —
/// it never claims a pass it did not earn.
#[cfg(target_os = "linux")]
#[test]
fn test_logging_ring_flush_follows_a_failed_write() -> Result<()> {
    // -- Setup & Fixtures
    let sink = FileLogSink::open("/dev/full")?;
    let ring = Arc::new(LogRing::default());
    let mut writer = LoggingWriter::new(sink.clone(), Arc::clone(&ring));

    // -- Exec: the line is recorded, and the device refuses it
    let written = writer.write_all(b"the disk refused this line\n");

    // -- Check: the failure is reported and licenses the dump
    assert!(written.is_err(), "the write does not reach the device");
    assert!(
        sink.needs_ring_dump(),
        "a lost write keeps the ring as evidence"
    );

    // -- Exec: the run ends into a file that takes the dump
    let temp = tempfile::tempdir()?;
    let dump_path = temp.path().join("agent-1.log");
    let dump_sink = FileLogSink::open(dump_path.clone())?;
    dump_sink.set_silenced(true);
    ring.flush_into(&dump_sink);

    // -- Check: the refused line survives the run
    assert_eq!(
        std::fs::read_to_string(&dump_path)?,
        "the disk refused this line\n---- ring dump (last 1 lines) ----\n"
    );
    Ok(())
}

#[test]
fn test_logging_floor_at_warn_raises_only_levels_below_warn() -> Result<()> {
    // -- Exec & Check
    for level in [LevelFilter::Off, LevelFilter::Error, LevelFilter::Warn] {
        assert_eq!(floor_at_warn(level), LevelFilter::Warn, "{level:?}");
    }
    for level in [LevelFilter::Info, LevelFilter::Debug, LevelFilter::Trace] {
        assert_eq!(floor_at_warn(level), level, "{level:?}");
    }
    Ok(())
}

#[test]
fn test_logging_writer_records_the_fallback_as_the_first_ring_line() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("nu-agent-log-1.log");
    let reason = "/blocked/logs/agent-alpha-1.log: Not a directory";
    let sink = FileLogSink::fallback(path.clone(), reason.to_string());
    let ring = Arc::new(LogRing::default());
    let writer = LoggingWriter::new(sink.clone(), Arc::clone(&ring));

    // -- Exec
    writer.record_fallback(reason);
    ring.flush_into(&sink);

    // -- Check: the notice names the file and the reason, ahead of any other line
    let content = std::fs::read_to_string(&path)?;
    let expected = format!("log sink fell back to {}: {reason}", path.display());
    assert_eq!(content.lines().next(), Some(expected.as_str()));
    Ok(())
}

#[test]
fn test_logging_panic_hook_dumps_the_ring_before_the_previous_hook() -> Result<()> {
    // -- Setup & Fixtures: an `off` run, whose ring is the only record
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let sink = FileLogSink::open(path.clone())?;
    sink.set_silenced(true);
    let ring = Arc::new(LogRing::default());
    ring.push("buffered before the panic");
    let pinned = first_panic_hook();
    let witness = path.clone();
    std::panic::set_hook(Box::new(move |_| {
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&witness)
            .and_then(|mut file| file.write_all(b"previous hook\n"));
    }));
    install_process_panic_hook(&sink, &ring);

    // -- Exec
    let panicked = std::panic::catch_unwind(|| panic!("boom")).is_err();
    pinned.install();

    // -- Check: the ring lands first, the chained hook still runs
    assert!(panicked, "the panic propagates");
    let content = std::fs::read_to_string(&path)?;
    let dump = content
        .find("buffered before the panic")
        .ok_or("the ring line reaches the file")?;
    let chained = content
        .find("previous hook")
        .ok_or("the previous hook still runs")?;
    assert!(dump < chained, "the ring lands before the previous hook");
    Ok(())
}

// region:    --- Off semantics

/// WHEN the level resolves to `off`, THEN the logger SHALL stay at warn for the
/// ring and the file SHALL be the silenced target — for `--log-level off` and
/// for `RUST_LOG=off`, which parses to the same level.
#[test]
fn test_logging_resolved_level_off_silences_the_sink_and_keeps_the_logger_at_warn() -> Result<()> {
    // -- Exec & Check
    assert_eq!(
        resolved_level(LevelFilter::Off),
        (LevelFilter::Warn, true),
        "off keeps the ring's warn floor and silences the file"
    );
    assert_eq!(
        "off".parse::<LevelFilter>()?,
        LevelFilter::Off,
        "RUST_LOG's off directive is the same level the flag names"
    );
    for level in [
        LevelFilter::Error,
        LevelFilter::Warn,
        LevelFilter::Info,
        LevelFilter::Debug,
        LevelFilter::Trace,
    ] {
        assert_eq!(
            resolved_level(level),
            (floor_at_warn(level), false),
            "{level:?} floors at warn and stays audible"
        );
    }
    Ok(())
}

/// WHEN the file target is silenced, THEN it SHALL accept every write and keep
/// none, while the ring in front of it records the lines as usual.
#[test]
fn test_logging_silenced_sink_keeps_nothing_while_the_ring_records() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let sink = FileLogSink::open(path.clone())?;
    let ring = Arc::new(LogRing::default());
    let mut writer = LoggingWriter::new(sink.clone(), Arc::clone(&ring));
    writer.write_all(b"audible line\n")?;
    writer.flush()?;

    // -- Exec: silence the file and log the line the ring must still hold.
    sink.set_silenced(true);
    writer.write_all(b"warn while off\n")?;
    writer.flush()?;

    // -- Check: the file kept the line before the silence and nothing after it.
    assert_eq!(std::fs::read_to_string(&path)?, "audible line\n");
    let dump_path = temp.path().join("dump.log");
    let dump_sink = FileLogSink::open(dump_path.clone())?;
    dump_sink.set_silenced(true);
    ring.flush_into(&dump_sink);
    let dumped = std::fs::read_to_string(&dump_path)?;
    assert!(
        dumped.contains("warn while off"),
        "the ring records what the silenced file drops: {dumped}"
    );

    // -- Exec: a later line is audible again.
    sink.set_silenced(false);
    writer.write_all(b"audible again\n")?;
    writer.flush()?;

    // -- Check
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "audible line\naudible again\n",
        "unsilencing resumes the file"
    );
    Ok(())
}

/// WHEN a silenced run ends, THEN its ring dump SHALL land in the same sink —
/// the lines were gathered for exactly that moment, so the dump is the one
/// write the silence does not cover.
#[test]
fn test_logging_silenced_run_dumps_the_ring_into_its_own_sink() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("agent-1.log");
    let sink = FileLogSink::open(path.clone())?;
    let ring = Arc::new(LogRing::default());
    let mut writer = LoggingWriter::new(sink.clone(), Arc::clone(&ring));
    sink.set_silenced(true);

    // -- Exec: a warning reaches the logger target, then the run ends.
    writer.write_all(b"[WARN] wedged mcp toggle: alpha\n")?;
    writer.flush()?;
    ring.flush_into(&sink);

    // -- Check: the file holds the dump and nothing else.
    let content = std::fs::read_to_string(&path)?;
    assert_eq!(
        content, "[WARN] wedged mcp toggle: alpha\n---- ring dump (last 1 lines) ----\n",
        "the silenced run keeps its formatted lines out and its dump in"
    );
    Ok(())
}

// endregion: --- Off semantics

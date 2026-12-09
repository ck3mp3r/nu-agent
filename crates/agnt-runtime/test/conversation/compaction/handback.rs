//! The hand-back paragraph every stored summary carries.
//!
//! After the splice, the summary block is the first thing the model reads. It
//! says nothing about how to behave, so a stale "In Progress" item reads as a
//! live instruction and the model redoes finished work. `handback::apply` appends
//! the paragraph that anchors the block: a checkpoint of earlier work, newer
//! messages after it as the live context, and the block itself as a record.

use crate::conversation::compaction::handback;
use rig_memory::SummaryState;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The leading text of every summary entry in the conversation, as rig-memory
/// writes it.
const FRAME_OPENS: &str =
    "The conversation history before this point was compacted into the following summary:";

/// The closing text of every summary entry in the conversation.
const FRAME_CLOSES: &str = "</summary>";

// region:    --- Test Support

/// A summary body as the summarizer writes it: section headers of its own, which
/// the hand-back paragraph must not join.
fn body() -> String {
    "## Goal\nShip the resolver fix\n\n## Progress\n### Done\n- [x] Reproduce\n\n### In Progress\n- [ ] Fix".to_owned()
}

/// The lines of `text` that the hand-back paragraph added: the ones `text` has
/// beyond its own first `body().lines().count()` lines.
fn appended<'t>(text: &'t str, body: &str) -> Vec<&'t str> {
    text.lines().skip(body.lines().count()).collect()
}

/// The file lists rig appends after a summary body, as a summary model that
/// copies them from its own input writes them at its body's end.
const COPIED_LISTS: &str = "\n\n<read-files>\nsrc/read.rs\n</read-files>\n\n<modified-files>\nsrc/written.rs\n</modified-files>";

/// The same two lists in the other order, as a model that reorders what it copies.
const COPIED_LISTS_REVERSED: &str = "\n\n<modified-files>\nsrc/written.rs\n</modified-files>\n\n<read-files>\nsrc/read.rs\n</read-files>";

/// The state a compaction stores: `summary` and the files rig lists after it.
fn state(summary: String) -> SummaryState {
    SummaryState {
        summary,
        read_files: vec!["src/read.rs".to_owned()],
        modified_files: vec!["src/written.rs".to_owned()],
    }
}

// endregion: --- Test Support

#[test]
fn apply_puts_the_handback_after_the_summary_body() -> Result<()> {
    // -- Setup & Fixtures
    let body = body();

    // -- Exec
    let wrapped = handback::apply(body.clone());

    // -- Check
    assert!(
        wrapped.starts_with(&body),
        "the summary body must stay whole at the start, got: {wrapped}"
    );
    assert!(
        !appended(&wrapped, &body).is_empty(),
        "the hand-back must follow the body, got: {wrapped}"
    );
    assert!(
        wrapped.ends_with("the two disagree."),
        "the hand-back must close the summary, got: {wrapped}"
    );
    Ok(())
}

#[test]
fn apply_states_the_handback() -> Result<()> {
    // -- Setup & Fixtures

    // -- Exec
    let wrapped = handback::apply("## Goal\nShip it".to_owned());

    // -- Check: the checkpoint framing, the build-on-it instruction, the live
    // context after the summary, and the record-not-request reading.
    assert!(
        wrapped.contains("checkpoint of earlier work"),
        "the hand-back must name the summary a checkpoint of earlier work, got: {wrapped}"
    );
    assert!(
        wrapped.contains("build on it") && wrapped.contains("do not repeat work"),
        "the hand-back must tell the model to build on the work and not repeat it, got: {wrapped}"
    );
    assert!(
        wrapped.contains("newest user request") && wrapped.contains("live context"),
        "the hand-back must name the kept messages as the live context, got: {wrapped}"
    );
    assert!(
        wrapped.contains("record of what was done and what remains, not as a new request"),
        "the hand-back must read the summary as a record, not a request, got: {wrapped}"
    );
    Ok(())
}

#[test]
fn apply_is_idempotent() -> Result<()> {
    // -- Setup & Fixtures
    let once = handback::apply(body());

    // -- Exec
    let twice = handback::apply(once.clone());

    // -- Check: a `/compact` update pass over an already wrapped summary stacks
    // nothing.
    assert_eq!(twice, once, "the hand-back must be applied exactly once");
    Ok(())
}

#[test]
fn apply_adds_no_section_header() -> Result<()> {
    // -- Setup & Fixtures
    let body = body();

    // -- Exec
    let wrapped = handback::apply(body.clone());

    // -- Check: the appended lines must not collide with the summary's own `##`
    // sections.
    let added: Vec<&str> = appended(&wrapped, &body);
    assert!(
        added.iter().all(|line| !line.starts_with("##")),
        "the hand-back must add no section header, got: {added:?}"
    );
    Ok(())
}

#[test]
fn apply_keeps_rigs_frame_around_the_summary() -> Result<()> {
    // -- Setup & Fixtures
    let state = state(handback::apply(body()));

    // -- Exec
    let message = state.message().ok_or("a non-empty summary has a message")?;

    // -- Check: rig writes the frame; the hand-back rides inside it.
    assert!(
        message.starts_with(FRAME_OPENS),
        "the entry must open with rig's frame, got: {message}"
    );
    assert!(
        message.ends_with(FRAME_CLOSES),
        "the entry must close with rig's frame, got: {message}"
    );
    assert!(
        message.contains("checkpoint of earlier work"),
        "the hand-back must sit inside the frame, got: {message}"
    );
    Ok(())
}

#[test]
fn apply_strips_copied_file_lists_from_the_tail() -> Result<()> {
    // -- Setup & Fixtures
    let body = body();

    // -- Exec & Check: a body that copies rig's lists at its end loses them, in
    // rig's order and in the order a model chose, so the paragraph follows the
    // summary text directly and rig's own tail-strip finds nothing to leave
    // behind.
    for lists in [COPIED_LISTS, COPIED_LISTS_REVERSED] {
        let wrapped = handback::apply(format!("{body}{lists}"));
        assert!(
            wrapped.starts_with(&body),
            "the summary body must stay whole at the start, got: {wrapped}"
        );
        assert!(
            !wrapped.contains("<read-files>") && !wrapped.contains("<modified-files>"),
            "the copied lists {lists:?} must not survive between the body and the paragraph, got: {wrapped}"
        );
        assert!(
            wrapped.ends_with("the two disagree."),
            "the hand-back must close the summary, got: {wrapped}"
        );
    }
    Ok(())
}

#[test]
fn apply_keeps_a_file_list_quoted_mid_body() -> Result<()> {
    // -- Setup & Fixtures
    let quoted = format!(
        "{}\n\n<read-files>\nsrc/quoted.rs\n</read-files>\n\n## Notes\nQuoted above.",
        body()
    );

    // -- Exec
    let wrapped = handback::apply(quoted.clone());

    // -- Check: only a block at the body's end is stripped; a block the model
    // quotes as content stays text.
    assert!(
        wrapped.contains("<read-files>\nsrc/quoted.rs\n</read-files>"),
        "a mid-body list block is content and must stay, got: {wrapped}"
    );
    assert!(
        appended(&wrapped, &quoted).len() > 1,
        "the hand-back must still follow a body with no tail lists, got: {wrapped}"
    );
    Ok(())
}

#[test]
fn apply_keeps_rigs_file_list_recovery() -> Result<()> {
    // -- Setup & Fixtures
    let state = state(handback::apply(format!("{}{COPIED_LISTS}", body())));
    let message = state.message().ok_or("a non-empty summary has a message")?;

    // -- Exec
    let read = SummaryState::read(&message);

    // -- Check: the paragraph sits between the body and the lists rig appends,
    // so the next compaction still recovers both lists and the whole summary.
    assert_eq!(
        read.read_files, state.read_files,
        "the read files must survive the next compaction's re-parse"
    );
    assert_eq!(
        read.modified_files, state.modified_files,
        "the modified files must survive the next compaction's re-parse"
    );
    assert!(
        read.summary.contains("checkpoint of earlier work"),
        "the summary must keep the hand-back on re-parse, got: {}",
        read.summary
    );
    assert!(
        !read.summary.contains("<read-files>") && !read.summary.contains("<modified-files>"),
        "the recovered summary must carry no stale copied lists, got: {}",
        read.summary
    );
    Ok(())
}

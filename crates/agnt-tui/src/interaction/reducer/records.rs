//! The record and control fold: what each bus datum does to the surface, and
//! the notice rows and permission card that come out of it.

use crate::state::{AppState, HISTORY_SOURCE_LABEL, PromptFacts, UiPhase};
use agnt_kernel::bus::{ControlCommand, LifecycleEvent, NarrationEvent};
use agnt_kernel::{
    CompactionRecord, CompactionSource, InferenceRecord, NoticeKind as RecordNotice,
    PermissionRecord, PromptStamps, SessionLifecycle, SessionRecord, StopCause, SummaryStage,
    ToolRecord, TurnRecord,
};

use super::RenderInput;

pub(crate) const PERMISSION_TIMEOUT_STATUS: &str = "permission request timed out — denied";

impl AppState {
    pub(super) fn reduce_input(&mut self, input: RenderInput<'_>) -> bool {
        match input {
            RenderInput::Control(ControlCommand::PermissionDecided { decision, .. }) => {
                self.reduce_permission_decided(*decision)
            }
            // A panel request: the surface owns what a panel looks like, so it
            // queues the action and applies it when the fold returns.
            RenderInput::Control(ControlCommand::SharedUiAction { action }) => {
                self.queue_launch_request(*action);
                true
            }
            // A prompt record is a row, never a submission: the loop dispatches
            // every turn from its own queue, so a peer's row arrives after the
            // dispatch, and a replayed row is history that the replay lane places.
            // The surface submits only through its own key lanes; a record that
            // reached the submit queue would run the prompt as a new user turn,
            // unattributed, behind the turn that already owns it.
            RenderInput::Record(record @ SessionRecord::Prompt(_)) => {
                self.fold_record(record);
                true
            }
            // A peer task that reached a terminal state is one user row, drawn
            // from the record it carries: the row names the carried task and its
            // peer label, so a live row and a replayed one cannot disagree.
            RenderInput::Record(record @ SessionRecord::A2aTask(_)) => {
                self.fold_record(record);
                true
            }
            RenderInput::Record(
                record @ SessionRecord::Inference(InferenceRecord::Started { .. }),
            ) => {
                self.llm
                    .started(&mut self.status, &mut self.phase, &mut self.input_locked);
                // The fold keys the streamed lanes on the call this record opens.
                self.fold_record(record);
                self.ensure_invariants();
                true
            }
            RenderInput::Narration(NarrationEvent::InferenceChunk {
                inference,
                aggregated,
                ..
            }) => self.fold_answer_chunk(*inference, aggregated),
            // A record chunk carries the same aggregated text a narrated one does:
            // the replay path publishes chunks on the stream, and both vocabularies
            // fold to one streamed block through the same fold.
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::Chunk {
                inference,
                aggregated,
                ..
            })) => self.fold_answer_chunk(*inference, aggregated),
            // The reasoning lane mirrors the text lane: the narrated copy keeps a
            // live surface's rail turning, the record copy is what a replay folds,
            // and both name the call they belong to.
            RenderInput::Narration(NarrationEvent::ReasoningChunk {
                inference,
                aggregated,
                ..
            }) => self.fold_reasoning_chunk(*inference, aggregated),
            RenderInput::Record(SessionRecord::Inference(InferenceRecord::ReasoningChunk {
                inference,
                aggregated,
                ..
            })) => self.fold_reasoning_chunk(*inference, aggregated),
            RenderInput::Record(
                record @ SessionRecord::Inference(InferenceRecord::ReasoningSettled { .. }),
            ) => {
                self.fold_record(record);
                self.scroll.scroll_transcript_to_bottom();
                true
            }
            RenderInput::Record(
                record @ SessionRecord::Inference(InferenceRecord::Completed { usage }),
            ) => {
                self.fold_record(record);
                self.llm.completed(&mut self.status, usage)
            }
            RenderInput::Record(
                record @ SessionRecord::Inference(InferenceRecord::Stopped { cause, reason }),
            ) => {
                // The fold closes both lanes and, for any stop but a user cancel,
                // records the reason as its own row.
                self.fold_record(record);
                if *cause == StopCause::UserCancelled {
                    // A user cancel is the surface's own report, not transcript
                    // content: it belongs on the status line, and the scroll stays
                    // where the reader left it.
                    self.status.message.set_notice(reason.trim());
                } else {
                    self.scroll.scroll_transcript_to_bottom();
                }
                true
            }
            RenderInput::Record(record @ SessionRecord::Tool(ToolRecord::Started { call })) => {
                self.fold_record(record);
                self.tool.start_call(&self.transcript, call);
                true
            }
            RenderInput::Record(
                record @ SessionRecord::Tool(ToolRecord::Completed { call, outcome, .. }),
            ) => {
                self.fold_record(record);
                self.tool.complete_call(call, outcome)
            }
            RenderInput::Record(
                record @ SessionRecord::Permission(PermissionRecord::Requested {
                    request_id, ..
                }),
            ) => {
                self.fold_record(record);
                // A replayed gate record is a request the session already settled:
                // the card attaches to its call and no prompt opens for it. The
                // replay latch closes at the first live turn, so a live request
                // keeps today's prompt.
                if !self.tool.replay_open() {
                    self.permission.open_prompt(request_id.as_str());
                    self.scroll.scroll_transcript_to_bottom();
                }
                self.ensure_invariants();
                true
            }
            RenderInput::Record(SessionRecord::Permission(PermissionRecord::TimedOut {
                request_id,
            })) => {
                let changed = self.permission.close_prompt_if(request_id.as_str());
                if changed {
                    self.status.message.set_message(PERMISSION_TIMEOUT_STATUS);
                }
                changed
            }
            // The echo records of the permission lifecycle are not rendered by the
            // TUI: the card is the only surface, and it closes on submission. A
            // policy resolution is the one that still owes the call its card: the
            // policy decided before any card was opened, so the record is the only
            // carrier of the card's trigger.
            RenderInput::Record(SessionRecord::Permission(
                PermissionRecord::Decided { .. }
                | PermissionRecord::Ignored { .. }
                | PermissionRecord::Cancelled { .. },
            )) => false,
            RenderInput::Record(
                record @ SessionRecord::Permission(PermissionRecord::AutoResolved { .. }),
            ) => self.fold_record(record).changed,
            RenderInput::Narration(NarrationEvent::InferenceOutputReset) => self.discard_streamed(),
            // A warning is footer state, not transcript content. The surface shows it
            // on the status line for as long as the marker lives and places no row:
            // no producer persists a warning, and a resumed session never replays
            // one. A turn error is the other transient narration the surface shows
            // and the one that closes the turn it reports.
            RenderInput::Narration(NarrationEvent::SystemMessage { kind, text }) => match kind {
                RecordNotice::Warning => {
                    self.status.message.set_warning(text);
                    true
                }
                // A transcript row is persisted content and arrives on the record
                // lane, which is what a replay publishes: a narrated system line has
                // no row of its own.
                RecordNotice::System => false,
                RecordNotice::TurnError => self.fold_turn_error(text),
            },
            // A persisted notice record. A system line is transcript content and gets
            // the one notice row. A warning record has no producer; folding one as a
            // no-op is what keeps a stray record from painting a row a footer warning
            // must never paint. A turn error is the row the fold records, and the
            // surface's part in it is the turn release it names.
            RenderInput::Record(record @ SessionRecord::Notice(notice)) => match notice.kind {
                RecordNotice::System => {
                    self.fold_record(record);
                    true
                }
                RecordNotice::Warning => false,
                RecordNotice::TurnError => {
                    self.fold_record(record);
                    self.release_turn()
                }
            },
            RenderInput::Record(
                record @ SessionRecord::Compaction(CompactionRecord::Started { source }),
            ) => {
                self.fold_record(record);
                self.compaction.started(source_label(Some(*source)))
            }
            // A split turn streams two passes into one block. The history pass is
            // the one the surface paints; the turn-prefix pass renders nothing
            // mid-flight — repainting under it would rewrite the rows the history
            // pass already showed. Its text still reaches the block through the
            // merged summary the completion carries.
            RenderInput::Record(SessionRecord::Compaction(CompactionRecord::SummaryChunk {
                stage: SummaryStage::TurnPrefix,
                ..
            })) => false,
            RenderInput::Record(
                record @ SessionRecord::Compaction(CompactionRecord::SummaryChunk {
                    source, ..
                }),
            ) => {
                self.fold_record(record);
                self.scroll.scroll_transcript_to_bottom();
                self.compaction.summary_chunk(source_label(Some(*source)))
            }
            RenderInput::Record(
                record @ SessionRecord::Compaction(CompactionRecord::Completed { source, .. }),
            ) => {
                self.fold_record(record);
                self.compaction
                    .completed(&mut self.status, source_label(*source))
            }
            RenderInput::Record(
                record @ SessionRecord::Compaction(CompactionRecord::Failed { source, .. }),
            ) => {
                self.fold_record(record);
                self.compaction
                    .failed(&mut self.status, source_label(Some(*source)))
            }
            RenderInput::Record(
                record @ SessionRecord::Compaction(CompactionRecord::Uncompacted { source }),
            ) => {
                self.fold_record(record);
                self.compaction
                    .uncompacted(&mut self.status, source_label(Some(*source)))
            }
            // The spine is the turn end's single observer: the executor publishes
            // this step on a successful turn and on a cancelled one, and the spine
            // never drops a step — so a lagged stream ring cannot strand the input
            // lock. Its ring record is display-only and releases nothing.
            RenderInput::Lifecycle(LifecycleEvent::TurnCompleted { .. }) => self.release_turn(),
            // The turn end's ring record is display-only for a live turn: the
            // stream ring is lossy, so it is never the observer of a release, and a
            // record that outlives a lag or folds after the next turn started
            // carries no state change. A replay batch is the exception: the switch
            // publishes the switched-to session's whole log through this fold, and
            // that log ends every turn it closed at rest, exactly as the startup
            // lane's boundary does. The latch closes on the first live turn's
            // start, so a live record still folds as a no-op.
            RenderInput::Record(SessionRecord::Turn(TurnRecord::Completed { .. })) => {
                if self.tool.replay_open() {
                    self.release_turn()
                } else {
                    false
                }
            }
            // A session boundary. A fresh start is a new transcript: `/new` mints
            // the session the surface now shows, so the rows of the session that
            // ended leave the screen and the startup banner takes their place. The
            // display does not cross the boundary either: a fresh start settles the
            // departed session exactly as a switch does. A hydrated start is a
            // resume — the history it loaded arrived with it, so the fold keeps every
            // row it has and pushes nothing of its own.
            RenderInput::Record(SessionRecord::Session(SessionLifecycle::Started {
                hydrated: false,
                ..
            })) => {
                self.clear_transcript();
                self.show_startup_logo();
                self.settle_previous_session();
                true
            }
            RenderInput::Record(SessionRecord::Session(SessionLifecycle::Started {
                hydrated: true,
                ..
            })) => false,
            // A switch moves the surface to another session: the rows of the
            // session that left go, the banner marks the new one, and the replay
            // that the switch publishes next appends the loaded history below it.
            // The replay folds here and ends at the first live turn's start.
            //
            // The display does not cross the boundary: `phase`, the input lock, the
            // open card, the compaction display, and the status line are the
            // surface's, not a session's, so the session that left can leave them
            // set. A cycle still owning the surface is a live turn and keeps its
            // state.
            RenderInput::Record(SessionRecord::Session(SessionLifecycle::Switched { .. })) => {
                self.clear_transcript();
                self.show_startup_logo();
                self.tool.open_replay();
                self.settle_previous_session();
                true
            }
            // The first live turn after a replay batch ends it: from here the gate
            // record is the only source of a card, exactly as it is for any live
            // turn. Every other lifecycle step folds as a no-op.
            RenderInput::Lifecycle(LifecycleEvent::TurnStarted { .. }) => {
                self.tool.close_replay();
                false
            }
            // The remaining vocabularies: the rest of the turn spine, the
            // narration markers the drawer has no row for, the records with no row,
            // and the control commands addressed to another owner. A compaction
            // request and the loop's own prompt intake are the loop's business,
            // never the surface's.
            RenderInput::Lifecycle(_)
            | RenderInput::Narration(_)
            | RenderInput::Record(_)
            | RenderInput::Control(_) => false,
        }
    }
}

/// The label this drawer puts on a compaction's source. A record that names no
/// source is a replayed one, and the drawer names that row itself.
fn source_label(source: Option<CompactionSource>) -> &'static str {
    match source {
        Some(CompactionSource::Auto) => "auto",
        Some(CompactionSource::Manual) => "slash",
        None => HISTORY_SOURCE_LABEL,
    }
}

/// The footer facts a prompt record carries, as the surface's own type.
///
/// The record's stamps are the facts the accepting boundary knew; the row the
/// record folds carries exactly these, never a re-derivation of the instant.
pub(crate) fn prompt_facts(stamps: &PromptStamps) -> PromptFacts {
    PromptFacts {
        millis: stamps.millis,
        model: stamps.model.clone(),
        agent: stamps.agent.clone(),
    }
}

impl AppState {
    /// The turn-end release: complete the turn's cycle, close a surviving card,
    /// and close the turn's transcript block.
    ///
    /// The live turn's spine completion owns it. The replay boundary owns it too:
    /// a replayed log ends every turn it closed at rest, exactly as the live turn
    /// did, so both call sites run this one sequence.
    pub(crate) fn release_turn(&mut self) -> bool {
        self.finalize_cycle();
        // A cancel can end the turn while a card is still up (A2A task cancel,
        // Ctrl-C quit+cancel). The request is gone by then, so the card must not
        // outlive the turn.
        self.permission.close_prompt();
        self.turn.finalize(
            &mut self.record_fold,
            &mut self.transcript,
            &mut self.status,
            &mut self.input_locked,
        )
    }

    /// Settle the display the session that left was showing.
    ///
    /// `phase`, the input lock, the open permission card, the compaction display,
    /// and the status line belong to the surface, not to a session, so the session
    /// that left can leave them set and the session that arrived would inherit them:
    /// a card that swallows every key, a spinner for a sweep whose rows the
    /// boundary's transcript clear dropped, and a marker with no lifetime of its own
    /// (`StatusMessageKind::Notice` has no TTL, so nothing but the next turn start
    /// retires it — and a replay of an empty history starts no turn). A prompt cycle
    /// still owning the surface is a live turn and keeps its state; with none, the
    /// display state is dropped and the invariant re-derives the rest.
    ///
    /// Both boundaries run it: a switch, whose replay restores the arriving history
    /// below the banner, and a fresh start, whose session has none to restore. The
    /// fold sits beside the live turn's own release: both write the event-fold state,
    /// and the reducer is its single writer.
    pub(crate) fn settle_previous_session(&mut self) {
        let live = self.active_prompt_id.is_some() || !self.pending_prompt_ids.is_empty();
        if !live {
            self.phase = UiPhase::Idle;
            self.input_locked = false;
            // The card answers a request the session that left owned: the resolver
            // dropped that request with its session, so the arriving surface must
            // not hold a card it can only dismiss.
            self.permission.close_prompt();
            self.compaction.clear();
            // The status line is the departing session's report to a surface no
            // cycle owns, so it does not cross either.
            self.status.message.clear();
        }
        self.ensure_invariants();
    }
}

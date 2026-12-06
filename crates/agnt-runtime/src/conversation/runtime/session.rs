//! The runtime's session surface: the picker catalog, the session switch, the
//! store-backed persistence, and the fuzzy id resolution behind them.

// region:    --- Session state

use std::sync::Arc;

use agnt_kernel::CompactionSource;
use agnt_kernel::bus::{
    CommandFacts, CompactionAvailability, FactRecord, LifecycleEvent, NarrationEvent,
};
use agnt_kernel::{CompactionRecord, NoticeKind, SessionId, SessionLifecycle, SessionRecord};

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::catalog::{PickerCatalog, PickerCatalogSource};
use crate::conversation::compaction::command_availability;
use crate::conversation::managers::SessionManager;
use crate::conversation::state::memory::MemoryOf;
use crate::protocol::contracts::UiMessageSnapshot;
use crate::session::SessionInfo;
use crate::session::management::{SessionPersistence, SessionState};

impl<Prov, Tools, Sess, Persona, Multi> PickerCatalogSource
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<Memory = MemoryOf>,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    fn picker_catalog(&self) -> PickerCatalog {
        PickerCatalog::new(
            self.cwd.clone(),
            self.paths.agents_dir.clone(),
            self.multi_agent.agents_config().clone(),
            Arc::clone(self.session.memory()),
            self.final_session_id.clone(),
        )
    }
}

impl<Prov, Tools, Sess, Persona, Multi> SessionState
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    fn clear_session(&mut self) {
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
    }

    fn new_session(&mut self) {
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
        let new_id = crate::session::resolver::generate_session_id();
        let prefix = crate::session::prefix::dir_prefix(&self.cwd);
        let new_id = format!("{prefix}-{new_id}");
        self.final_session_id = Some(new_id.clone());
        // A new session starts with no usage of its own.
        self.session_usage.reset();
        // The mint publishes its own record and spine row: the surface derives
        // the transcript clear from the `Started` record, so the clear cannot
        // be reordered against the new session's records.
        let _ = self
            .bus
            .stream()
            .publish(SessionRecord::Session(SessionLifecycle::Started {
                session_id: SessionId::new(new_id.clone()),
                hydrated: false,
            }));
        let _ = self
            .bus
            .lifecycle()
            .publish(LifecycleEvent::SessionStarted {
                session_id: new_id,
                hydrated: false,
            });
        // A fresh session holds nothing to summarize and nothing to undo, and the
        // pair the session the runtime just left carried does not survive the
        // switch. The minted pair is the kernel default: it reads no store, and a
        // session with no conversation yet answers exactly those two reasons.
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(CommandFacts::default()));
    }
}

// endregion: --- Session state

// region:    --- Session persistence

impl<Prov, Tools, Sess, Persona, Multi> SessionPersistence
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send + Sync,
    Tools: ToolManager + Send + Sync,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        > + Send
        + Sync,
    Persona: PersonaManager + Send + Sync,
    Multi: MultiAgentManager + Send + Sync,
{
    fn cwd(&self) -> &std::path::Path {
        &self.cwd
    }

    fn current_session_id(&self) -> Option<&str> {
        self.final_session_id.as_deref()
    }

    fn session_usage(&self) -> crate::hook::TurnUsageTotals {
        self.session_usage.totals()
    }

    async fn run_compaction(&mut self, source: CompactionSource) -> Result<(), String> {
        let Some(session_id) = self.final_session_id.clone() else {
            return Ok(());
        };

        // One read, computed once and published for every surface: a session the
        // sweep's own planner prepares nothing for — no conversation yet, only what
        // a compaction already replaced, or a conversation inside the kept window —
        // is not dispatched at all, and the refusal is the notice it is owed. The
        // same read answers the undo, which the pair carries.
        let facts = command_availability(
            self.session.inner_memory(),
            &session_id,
            self.compaction.settings(),
        )
        .await;
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(facts.clone()));
        if let CompactionAvailability::Unavailable(reason) = facts.compact {
            // The refusal is footer feedback on the transient lane: the surface
            // shows it while it shows, and nothing persists it — a resumed
            // session replays no warning row.
            let _ = self.bus.narration().publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: reason,
            });
            return Ok(());
        }

        // A compaction reads the model, and it is the second consumer of the
        // shared slot: the turn executor owns the build. So the sweep takes the
        // yielding form and never waits on a build. A slot a switch left stale,
        // or one another consumer is building, yields: the request is published
        // as the row it is — asked for, not started — no sweep begins, and the
        // loop's compaction slot stays free for the next attempt.
        let Some(model) = self.dyn_model.try_built() else {
            let _ =
                self.bus
                    .stream()
                    .publish(SessionRecord::Compaction(CompactionRecord::Requested {
                        source,
                    }));
            return Ok(());
        };

        // Run compaction against the rig-memory store of the session: the splice
        // `compact()` makes IS what the next run loads. `run_compaction` emits
        // `Started`/`SummaryChunk`/`Completed`/`Failed` (via `compact()`).
        let path = crate::hook::chain::CompactionPath::new(
            self.session.inner_memory(),
            &self.compaction,
            &self.meter,
            &self.store_latch,
            &model,
        );
        let _ = crate::hook::chain::run_compaction(
            &session_id,
            &path,
            source,
            self.bus.stream(),
            self.bus.narration(),
            self.bus.lifecycle(),
        )
        .await;
        // The summary has landed, so the pair every surface derives its rows from
        // is the post-compaction one: the sweep is spent and the undo now has
        // something to put back. A sweep that failed leaves the store as it was,
        // so the read answers the same pair it did before.
        self.publish_compaction_availability().await;
        Ok(())
    }

    async fn uncompact(&mut self, source: CompactionSource) -> Result<(), String> {
        let Some(session_id) = self.final_session_id.clone() else {
            return Ok(());
        };

        // The undo answers from the same read as its row: with no summary in the
        // conversation there is nothing to put back, so the undo is not dispatched
        // and the refusal is the notice it is owed.
        let facts = command_availability(
            self.session.inner_memory(),
            &session_id,
            self.compaction.settings(),
        )
        .await;
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(facts.clone()));
        if let CompactionAvailability::Unavailable(reason) = facts.uncompact {
            // The refusal is footer feedback on the transient lane, exactly as the
            // compact refusal beside it is.
            let _ = self.bus.narration().publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: reason,
            });
            return Ok(());
        }

        // The undo reads the session's own rig-memory log and writes the
        // restored conversation back: the entries the newest summary replaced
        // are what comes back. `undo::uncompact` publishes the outcome.
        let result = crate::conversation::compaction::undo::uncompact(
            &session_id,
            self.session.inner_memory(),
            source,
            self.bus.stream(),
            self.bus.narration(),
            self.bus.lifecycle(),
        )
        .await;
        if result.is_ok() {
            // The restored context is what the next decision meters whole, and
            // the store answered: clear both session-scoped inputs, as a
            // successful compaction does.
            reset_session_scoped_inputs(&self.store_latch, &self.meter);
            // The summary is gone, so the pair flips back: the restored entries are
            // what a sweep would cut, and the undo has nothing left to put back.
            self.publish_compaction_availability().await;
        }
        result
    }

    async fn load_session(&mut self, session_id: &str) -> Result<Vec<UiMessageSnapshot>, String> {
        let memory = Arc::clone(self.session.memory());

        // Phase 1: exact match; Phase 2: suffix, then contains, over the
        // sessions the rig-memory store holds.
        let matched_id = if rig_holds(&memory, session_id).await? {
            session_id.to_string()
        } else {
            let sessions = memory
                .session_ids()
                .await
                .map_err(|e| format!("Failed to list sessions: {e}"))?;
            fuzzy_session_id(&sessions, session_id)?
        };

        // Phase 3: update state and hydrate. The facts are read once; the same
        // read answers the join, the statuses, and the turns.
        let facts = rig_session_facts(&memory, &matched_id).await;
        let entries = rig_messages(&memory, &matched_id, &facts.entry_turns()).await?;
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
        self.final_session_id = Some(matched_id.clone());
        self.session.inner_memory().warn_repairs(&matched_id).await;
        // The switch starts a new session's usage: the totals cover the
        // session the runtime is attached to, not the one it left.
        self.session_usage.reset();
        // The session the surface now shows is the one `/compact` answers for.
        self.publish_compaction_availability().await;

        let snapshots = crate::session::resolver::hydrate_transcript_messages(
            &entries,
            &self.cwd,
            &facts.status_map(),
            &facts.error_kind_map(),
            &facts.turns,
            &facts.completion_records(),
            &facts.gates,
        );
        Ok(self.fill_gate_previews(snapshots).await)
    }

    async fn list_sessions(&self, cwd: &std::path::Path) -> Result<Vec<SessionInfo>, String> {
        self.picker_catalog().with_cwd(cwd).list_sessions().await
    }

    async fn attach_session(&mut self, session_id: &str) -> Result<Vec<UiMessageSnapshot>, String> {
        let memory = Arc::clone(self.session.memory());
        // One facts read answers the keyed join, the statuses, and the turns: the
        // attach path joins exactly as the startup resolver does.
        let facts = rig_session_facts(&memory, session_id).await;
        let entries = if rig_holds(&memory, session_id).await? {
            rig_messages(&memory, session_id, &facts.entry_turns()).await?
        } else {
            Vec::new()
        };

        // Switch the runtime to the derived session.
        reset_session_scoped_inputs(&self.store_latch, &self.meter);
        self.final_session_id = Some(session_id.to_string());
        self.session.inner_memory().warn_repairs(session_id).await;
        // The attach starts a new session's usage: the totals cover the
        // session the runtime is attached to, not the one it left.
        self.session_usage.reset();
        // The session the surface now shows is the one `/compact` answers for: a
        // rehydrated session that ends in its compaction says so at once.
        self.publish_compaction_availability().await;

        let (statuses, error_kinds, turns) =
            (facts.status_map(), facts.error_kind_map(), &facts.turns);
        let snapshots = crate::session::resolver::hydrate_transcript_messages(
            &entries,
            &self.cwd,
            &statuses,
            &error_kinds,
            turns,
            &facts.completion_records(),
            &facts.gates,
        );
        Ok(self.fill_gate_previews(snapshots).await)
    }
}

// endregion: --- Session persistence

/// Clear the hook inputs that describe the session the runtime is leaving.
///
/// Every active-session switch (`clear_session`, `new_session`, `load_session`,
/// `attach_session`) goes through here: a store-dead latch and a last reported
/// token count belong to one conversation, so neither survives a switch to
/// another.
fn reset_session_scoped_inputs(
    store_latch: &crate::hook::StoreLatch,
    meter: &crate::hook::AnchorMeter,
) {
    *store_latch
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    meter.reset();
}

/// A fuzzy pass over stored session ids: the narrower suffix pass, then the
/// substring pass.
#[derive(Clone, Copy)]
enum FuzzyPass {
    Suffix,
    Contains,
}

impl FuzzyPass {
    fn matches(self, id: &str, needle: &str) -> bool {
        match self {
            Self::Suffix => id.ends_with(needle),
            Self::Contains => id.contains(needle),
        }
    }
}

/// The stored session id `session_id` names, matched by suffix first and by
/// substring second, case-insensitively. A pass that matches more than one id
/// is ambiguous: it rejects with the candidate ids rather than resolving to
/// whichever the store happened to list first.
fn fuzzy_session_id(sessions: &[String], session_id: &str) -> Result<String, String> {
    let needle = session_id.to_ascii_lowercase();
    for pass in [FuzzyPass::Suffix, FuzzyPass::Contains] {
        let mut candidates: Vec<String> = Vec::new();
        for id in sessions {
            if pass.matches(&id.to_ascii_lowercase(), &needle) && !candidates.contains(id) {
                candidates.push(id.clone());
            }
        }
        match candidates.as_slice() {
            [] => {}
            [only] => return Ok(only.clone()),
            many => {
                return Err(format!(
                    "Session '{session_id}' is ambiguous; it matches {} sessions: {}",
                    many.len(),
                    many.join(", ")
                ));
            }
        }
    }
    Err(format!("Session '{session_id}' not found"))
}

/// Whether the rig-memory store holds a log for `session_id`.
async fn rig_holds(
    memory: &crate::session::CachedMemory,
    session_id: &str,
) -> Result<bool, String> {
    memory
        .rig_holds(session_id)
        .await
        .map_err(|e| format!("Failed to open session '{session_id}': {e}"))
}

/// The entries of `session_id`, read from the rig-memory store: each message
/// with the author the store records for it, joined to the turn that persisted
/// it by rig's key — the same keyed join the startup resolver makes.
async fn rig_messages(
    memory: &crate::session::CachedMemory,
    session_id: &str,
    turns: &std::collections::HashMap<agnt_storage::MessageKey, i64>,
) -> Result<Vec<crate::session::resolver::StoredEntry>, String> {
    let store = memory
        .rig_store(session_id)
        .await
        .map_err(|e| format!("Failed to open session '{session_id}': {e}"))?;
    let session = session_id.to_owned();
    let loaded =
        crate::session::blocking::on_pool(move || rig_memory::load(&*store, &session)).await;
    let conversation = match loaded {
        Ok(Ok(conversation)) => conversation,
        Ok(Err(e)) => return Err(format!("Failed to load session '{session_id}': {e}")),
        Err(e) => return Err(format!("Failed to load session '{session_id}': {e}")),
    };
    Ok(conversation
        .entries()
        .map(|entry| {
            let key = crate::session::settle::entry_keys([entry]);
            crate::session::resolver::StoredEntry {
                message: entry.message.clone(),
                author: entry.author.cloned(),
                turn_seq: key.first().and_then(|key| turns.get(key)).copied(),
            }
        })
        .collect())
}

/// The facts of `session_id`: the entry attributions, the call statuses, and the
/// settled turns, read once from the fact tables. A session whose facts cannot
/// be read hydrates as one that carries none: its rows read their stored
/// verdict and no entry carries a turn.
async fn rig_session_facts(
    memory: &crate::session::CachedMemory,
    session_id: &str,
) -> crate::session::settle::SessionFacts {
    use crate::session::settle::SessionFacts;
    let facts = match memory.facts().await {
        Ok(facts) => facts,
        Err(error) => {
            log::warn!("failed to open the session's fact tables for '{session_id}': {error}");
            return SessionFacts::default();
        }
    };
    match facts.read(session_id).await {
        Ok(facts) => facts,
        Err(error) => {
            log::warn!("failed to read the tool statuses for '{session_id}': {error}");
            SessionFacts::default()
        }
    }
}

// endregion: --- Support

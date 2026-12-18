//! The mode's side of a confirmed picker row: the switch it applies, and the row
//! the loop paints.
//!
//! The loop hands over the runtime request its pool named and reads the answer
//! here: the identity now active, or the reason nothing became active. A session
//! switch also carries the attached session's transcript, so the loop repaints
//! what the user is now talking into; a theme switch carries the theme now active,
//! so the loop repaints in it.
//!
//! A switch confirmed while a turn runs is deferred by the select order, not by a queue
//! kept here: the select loop is inside the turn's arm while that turn runs, so the
//! request waits in its channel and this function applies it the moment the turn
//! finishes — in the order the user confirmed things. The loop states the wait on its
//! status line when the submission arrives, and the select's order is the queue the
//! documentation names (:952).

use std::sync::mpsc::Sender;

use agnt_render::ThemeName;
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::orchestrator::events::UiRequest;
use agnt_runtime::protocol::events::SessionRecord;
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::protocol::picker::AgentPickerOption;
use agnt_runtime::session::management::SessionPersistence;
use agnt_runtime::theme_pref::ThemePreference;
use agnt_tty::transcript_view::TranscriptView;
use agnt_tty::{AttachedSession, LoopPaint, RenderInput, SwitchReport, UiRenderer};

use super::super::tty::{TtyModeOptions, content_columns};
use super::location::SessionLocation;

// region:    --- Functions

/// Read the three picker catalogs from the runtime this session holds.
///
/// One read each at startup: the model list the config resolved, the persona
/// summaries, and the session listing. A session listing that cannot be read
/// leaves the picker empty rather than failing the session, and the reason is
/// logged. The ink the loop draws its own rows in is the mode's to resolve, so it
/// rides along unset here and the caller fills it.
pub(super) async fn picker_catalogs<R>(runtime: &R) -> LoopPaint
where
    R: RuntimeAccess + SessionPersistence + ModelSwitching,
{
    let active_model = runtime.active_model();
    let models = runtime
        .startup_plugin_config()
        .map(|config| config.model_picker_catalog(&active_model))
        .unwrap_or_default();
    let agents = runtime
        .available_agent_summaries()
        .iter()
        .map(AgentPickerOption::from)
        .collect();
    let cwd = runtime.mcp_caller_cwd().map_or_else(
        || std::path::PathBuf::from("."),
        std::path::Path::to_path_buf,
    );
    let sessions = match runtime.list_sessions(&cwd).await {
        Ok(sessions) => sessions,
        Err(reason) => {
            log::warn!("the session picker opens empty: {reason}");
            Vec::new()
        }
    };
    agnt_tty::LoopPaint {
        models,
        agents,
        sessions,
        // The theme pool is the render layer's own list: the mode resolves no
        // theme of its own, so the picker offers exactly the names a
        // config value, a flag, and the preference file accept.
        themes: agnt_render::ThemeName::all().to_vec(),
        ..agnt_tty::LoopPaint::default()
    }
}

/// Apply the theme a confirmed picker row named: resolve the name, persist the
/// preference, and answer the row the loop paints.
///
/// The apply is both halves or neither: a theme whose preference does not save is
/// left unapplied, so the frame the user reads and the preference the next session
/// starts from never disagree. The mode's own copy moves here, because every frame
/// folded after this one is drawn in the theme now active.
pub(crate) fn apply_theme<R>(
    runtime: &R,
    options: &mut TtyModeOptions,
    name: &str,
    switches: &Sender<SwitchReport>,
) where
    R: RuntimeAccess,
{
    let report = match adopt_theme(options, &runtime.paths().theme_path, name) {
        Ok(theme) => {
            log::info!("the theme picker applied {}", theme.kebab_name());
            SwitchReport::Theme(Ok(theme))
        }
        Err(reason) => {
            log::warn!("the theme picker applied nothing: {reason}");
            SwitchReport::Theme(Err(reason))
        }
    };
    // A closed channel means the loop has quit, and a row nobody reads needs no
    // second report.
    if switches.send(report).is_err() {
        log::warn!("the theme's answer reached no one: the loop is gone");
    }
}

/// Apply the switch a confirmed picker row named, and answer the row the loop
/// paints.
///
/// The loop is the surface the user reads, so the outcome it is handed is the
/// fact the log records: the session as it runs now, or the reason nothing became
/// active. A session switch also hands back the attached session's transcript —
/// the rows the mode folded from the records the attach returned — so the loop
/// repaints what the user is now talking into.
///
/// `location` is where the session runs, read once at loop open: a switch moves the
/// identity the session runs as, never the directory it runs in.
pub(crate) async fn apply_selection<R>(
    runtime: &mut R,
    options: &TtyModeOptions,
    request: UiRequest,
    switches: &Sender<SwitchReport>,
    location: &SessionLocation,
) where
    R: ModelSwitching + SessionPersistence,
{
    let report = match request {
        UiRequest::SwitchModel { spec } => match runtime.switch_model(&spec).await {
            Ok((identity, _)) => {
                log::info!("the model picker switched to {identity}");
                SwitchReport::Model(Ok(location.status(runtime)))
            }
            Err(reason) => {
                log::warn!("the model picker switched nothing: {reason}");
                SwitchReport::Model(Err(reason))
            }
        },
        UiRequest::SwitchAgent { name } => match runtime.switch_agent(&name).await {
            Ok(identity) => {
                log::info!("the agent picker switched to {identity}");
                SwitchReport::Agent(Ok(location.status(runtime)))
            }
            Err(reason) => {
                log::warn!("the agent picker switched nothing: {reason}");
                SwitchReport::Agent(Err(reason))
            }
        },
        UiRequest::SwitchSession { id } => match runtime.attach_session(&id).await {
            Ok(records) => {
                // The store may resolve a partial id to a longer stored one, and the
                // runtime attaches to that: the log names the session the user is on
                // now, not the fragment they typed. The surface reads the transcript
                // itself, so the row it paints is that content and no name of it.
                let identity = runtime
                    .current_session_id()
                    .map_or_else(|| id.clone(), str::to_string);
                log::info!("the session picker attached {identity}");
                let attached = AttachedSession::new(
                    fold_rows(options, &records, Some(runtime.cwd())),
                    location.status(runtime),
                );
                SwitchReport::Session(Ok(attached))
            }
            Err(reason) => {
                log::warn!("the session picker attached nothing: {reason}");
                SwitchReport::Session(Err(reason))
            }
        },
        // The loop emits the three switches alone: every other request belongs to
        // a surface that drives the orchestrator.
        _ => {
            log::warn!("the loop emitted a request this mode does not apply");
            return;
        }
    };
    // A closed channel means the loop has quit, and a row nobody reads needs no
    // second report.
    if switches.send(report).is_err() {
        log::warn!("the switch's answer reached no one: the loop is gone");
    }
}

// endregion: --- Functions

// region:    --- Support

/// Persist `name` as the session's theme, and move the mode's own copy to it.
///
/// The file the preference lands in is the one the next session reads it from, so
/// the two spellings agree by construction: the name is stored in the canonical
/// kebab-case form, whatever the row wrote back.
fn adopt_theme(
    options: &mut TtyModeOptions,
    path: &std::path::Path,
    name: &str,
) -> core::result::Result<ThemeName, String> {
    let theme = ThemeName::from_name(name).ok_or_else(|| format!("unknown theme '{name}'"))?;
    let preference = ThemePreference {
        theme: Some(theme.kebab_name().to_string()),
    };
    preference
        .save_to(path)
        .map_err(|err| format!("the theme preference did not save: {err}"))?;
    options.theme_name = theme;
    Ok(theme)
}

/// The records a mode read, folded into the rows the loop paints.
///
/// One drawer serves both: a rehydrated session's frame, a settled turn's frame,
/// and a dispatch's — planned by the same fold, so what the loop repaints is what
/// a turn under this mode would have painted.
pub(super) fn fold_rows(
    options: &TtyModeOptions,
    records: &[SessionRecord],
    cwd: Option<&std::path::Path>,
) -> Vec<String> {
    let mut view = TranscriptView::new(
        std::io::sink(),
        content_columns(options.is_terminal),
        options.is_terminal,
        options.ui_policy,
        agnt_render::Theme::from(&options.theme_name.resolve()),
    );
    if let Some(cwd) = cwd {
        view = view.with_cwd(cwd);
    }
    for record in records {
        view.draw(RenderInput::Record(record));
    }
    view.rows()
}

// endregion: --- Support

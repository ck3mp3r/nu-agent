//! The loop's input source: terminal events in, `LoopMsg` out, and no terminal
//! library type anywhere between them.
//!
//! The shape is the TUI's input thread, in the loop's vocabulary. A dedicated OS
//! thread blocks in `crossterm::event::read()`, decodes what it read, and submits
//! one message per event to the loop's sink. A thread, not a task: a pending read
//! would stall runtime shutdown, and a detached thread is torn down with the
//! process instead.

use std::thread::JoinHandle;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::executor::LoopMsgLog;
use super::msg::{LoopKey, LoopMsg};

// region:    --- Types

/// Where the reader takes its events from.
///
/// The seam is the message, not the terminal event: an implementation answers
/// with the loop's vocabulary already, so no crossterm type can reach the loop
/// through this trait. A scripted source drives the reader in a test, and the
/// source that blocks on the process terminal is the host's, beside the thread it
/// runs on.
pub(crate) trait LoopInputSource {
    /// The next message the terminal delivered, or `None` when the event has no
    /// meaning for the loop.
    fn read_msg(&mut self) -> Result<Option<LoopMsg>, String>;
}

/// The reader: one source, one sink, and the loop in between.
pub(crate) struct LoopReader<S, L> {
    source: S,
    log: L,
}

// endregion: --- Types

// region:    --- Constructors

impl<S, L> LoopReader<S, L>
where
    S: LoopInputSource,
    L: LoopMsgLog,
{
    pub fn new(source: S, log: L) -> Self {
        Self { source, log }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl<S, L> LoopReader<S, L>
where
    S: LoopInputSource,
    L: LoopMsgLog,
{
    /// Read the terminal until it fails or the loop stops listening.
    ///
    /// One terminal event, one message: nothing is batched, and nothing is
    /// re-decoded on the loop's side. An event the loop has no use for (a
    /// release, a mouse notch) is no message, never a guessed one.
    pub fn run(&mut self) -> Result<(), String> {
        loop {
            let Some(msg) = self.source.read_msg()? else {
                continue;
            };
            if !self.log.deliver(msg) {
                return Ok(());
            }
        }
    }
}

impl<S, L> LoopReader<S, L>
where
    S: LoopInputSource + Send + 'static,
    L: LoopMsgLog + Send + 'static,
{
    /// Read on a thread of its own.
    ///
    /// The handle is the caller's: dropping it detaches the thread, which is what
    /// a loop that lives until the process does wants, and joining it is how a
    /// test proves the reader read. A thread, not a task — a read the user never
    /// satisfies must not hold up runtime shutdown.
    pub fn spawn(self) -> Result<JoinHandle<()>, String> {
        std::thread::Builder::new()
            .name("tty-loop-input".to_string())
            .spawn(move || {
                let mut reader = self;
                if let Err(err) = reader.run() {
                    log::warn!("tty loop reader stopped: {err}");
                }
            })
            .map_err(|err| format!("failed to spawn the tty loop reader: {err}"))
    }
}

// endregion: --- Methods

// region:    --- Support

/// Decode one terminal event into the loop's vocabulary.
///
/// Total over what the loop interprets and silent about the rest: this is the
/// boundary where a terminal library type stops, so every arm answers with the
/// loop's own value or with nothing at all.
pub(crate) fn decode_event(event: Event) -> Option<LoopMsg> {
    match event {
        Event::Key(key_event) => decode_key(key_event).map(LoopMsg::Key),
        Event::Paste(text) => Some(LoopMsg::Paste(text)),
        Event::Resize(columns, rows) => Some(LoopMsg::Resize { columns, rows }),
        // The loop draws one prompt line and no scrollback: a mouse notch or a
        // click names a row this surface has nothing for.
        Event::Mouse(_) | Event::FocusGained | Event::FocusLost => None,
    }
}

/// Decode one key event, dropping the ones the loop never interprets.
///
/// The arms are the TUI's, one for one: the two surfaces answer the same
/// terminal the same way, and a chord neither interprets is no key rather than a
/// `Char` with a modifier the reducer would then have to re-check.
fn decode_key(key_event: KeyEvent) -> Option<LoopKey> {
    if key_event.kind != KeyEventKind::Press && key_event.kind != KeyEventKind::Repeat {
        return None;
    }

    let key = match key_event.code {
        KeyCode::Char('c') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlC,
        KeyCode::Char('u') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlU,
        KeyCode::Char('d') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlD,
        KeyCode::Char('p') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlP,
        KeyCode::Char('n') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlN,
        KeyCode::Char('j') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlJ,
        KeyCode::Char('k') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlK,
        KeyCode::Char('t') if key_event.modifiers.contains(KeyModifiers::CONTROL) => LoopKey::CtrlT,
        KeyCode::Char(_)
            if key_event.modifiers.intersects(
                KeyModifiers::CONTROL
                    | KeyModifiers::ALT
                    | KeyModifiers::SUPER
                    | KeyModifiers::HYPER
                    | KeyModifiers::META,
            ) =>
        {
            return None;
        }
        KeyCode::Char(ch) => LoopKey::Char(ch),
        KeyCode::Enter if key_event.modifiers.contains(KeyModifiers::ALT) => LoopKey::AltEnter,
        KeyCode::Enter if key_event.modifiers.contains(KeyModifiers::SHIFT) => LoopKey::ShiftEnter,
        KeyCode::Enter => LoopKey::Enter,
        KeyCode::Backspace => LoopKey::Backspace,
        KeyCode::Delete => LoopKey::Delete,
        KeyCode::Left => LoopKey::Left,
        KeyCode::Right => LoopKey::Right,
        KeyCode::Home => LoopKey::Home,
        KeyCode::End => LoopKey::End,
        KeyCode::Up => LoopKey::Up,
        KeyCode::Down => LoopKey::Down,
        KeyCode::PageUp => LoopKey::PageUp,
        KeyCode::PageDown => LoopKey::PageDown,
        KeyCode::Tab => LoopKey::Tab,
        KeyCode::BackTab => LoopKey::BackTab,
        KeyCode::Esc => LoopKey::Esc,
        KeyCode::Null
        | KeyCode::CapsLock
        | KeyCode::ScrollLock
        | KeyCode::NumLock
        | KeyCode::PrintScreen
        | KeyCode::Pause
        | KeyCode::Menu
        | KeyCode::KeypadBegin
        | KeyCode::Media(_)
        | KeyCode::Modifier(_)
        | KeyCode::Insert
        | KeyCode::F(_) => return None,
    };

    Some(key)
}

// endregion: --- Support

// region:    --- Trait Implementations

/// The process terminal: one event per blocking read.
///
/// The production source. It blocks in crossterm's own read on the thread the
/// reader spawned, decodes what it read, and answers the loop's vocabulary — so
/// no terminal library type reaches the loop, and a read the user never satisfies
/// blocks only this thread.
pub(crate) struct TerminalSource;

impl LoopInputSource for TerminalSource {
    fn read_msg(&mut self) -> Result<Option<LoopMsg>, String> {
        loop {
            let event = crossterm::event::read()
                .map_err(|err| format!("the terminal read failed: {err}"))?;
            if let Some(msg) = decode_event(event) {
                return Ok(Some(msg));
            }
        }
    }
}

// endregion: --- Trait Implementations

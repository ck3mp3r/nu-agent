//! The clipboard seam: the yank's copy, the route the environment selects, the
//! native pasteboard write, and the OSC 52 escape for a remote session.

use std::io::Write;

use super::RuntimeCoordinator;

// region:    --- Types

/// The clipboard backend a run asks for: `auto` lets the environment decide,
/// `native` and `osc52` pin it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardMode {
    /// The environment selects: OSC 52 when the session is remote or inside a
    /// multiplexer, the pasteboard otherwise.
    #[default]
    Auto,
    /// The OS pasteboard, even over SSH or inside a multiplexer.
    Native,
    /// OSC 52 through the terminal, even on a local session.
    Osc52,
}

/// How the OSC 52 escape is framed for the multiplexer the session runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Osc52Frame {
    /// No multiplexer: the escape goes out as it stands.
    #[default]
    Plain,
    /// tmux: a `tmux;` DCS passthrough. tmux strips one escape from every pair, so
    /// the inner escape is doubled to arrive whole.
    Tmux,
    /// screen: a bare DCS around the escape.
    Screen,
}

/// The clipboard route the environment selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClipboardRoute {
    /// The OS pasteboard.
    Pasteboard,
    /// OSC 52 through the terminal's own output stream.
    Osc52(Osc52Frame),
}

/// Where the yank's copy goes.
#[derive(Debug, Clone, Copy)]
pub(super) enum ClipboardTarget {
    /// The OS pasteboard: a blocking pasteboard call, so it runs on the blocking
    /// pool and never on the loop task.
    Pasteboard(fn(&str) -> Result<(), String>),
    /// OSC 52 on the terminal's output stream: a small non-blocking write, so it
    /// runs on the loop task, where it orders with the frames on the same handle.
    Osc52 {
        frame: Osc52Frame,
        out: fn(&str) -> Result<(), String>,
    },
}

// endregion: --- Types

impl ClipboardMode {
    /// Every mode a config key or a flag may name, in help order.
    pub fn all() -> [Self; 3] {
        [Self::Auto, Self::Native, Self::Osc52]
    }

    /// The mode a flag or a config value names.
    ///
    /// The one place that text is read: the flag parser and the config key both
    /// call it, so no two of them can name different backends.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "native" => Some(Self::Native),
            "osc52" => Some(Self::Osc52),
            _ => None,
        }
    }

    /// The value this mode is written as.
    pub fn as_name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Native => "native",
            Self::Osc52 => "osc52",
        }
    }
}

impl RuntimeCoordinator {
    /// Hand a pending yank to its target.
    ///
    /// The pasteboard is blocking OS IPC, so it never runs on the loop task: the
    /// copy goes to the blocking pool, one copy in flight at a time. A request set
    /// while one runs stays pending and starts on the first flush after
    /// [`Self::poll_clipboard_outcome`] folds the outcome. An OSC 52 escape is a
    /// small non-blocking write, so it goes out here, on the loop task, in frame
    /// order.
    pub(super) fn flush_clipboard_request(&mut self) {
        if self.clipboard_copy.is_some() {
            return;
        }
        let Some(text) = self.state.input.take_clipboard_request() else {
            return;
        };
        match self.clipboard_target {
            ClipboardTarget::Pasteboard(writer) => {
                self.clipboard_copy = Some(tokio::task::spawn_blocking(move || writer(&text)));
            }
            ClipboardTarget::Osc52 { frame, out } => {
                if let Err(error) = write_osc52(out, &text, frame) {
                    self.state
                        .status
                        .message
                        .set_message(format!("Clipboard copy failed: {error}"));
                    self.mark_render_needed();
                }
            }
        }
    }

    /// Fold a finished copy, if there is one. Returns whether the fold changed
    /// the rendered state.
    ///
    /// Only a finished handle is awaited, so this never waits: a copy still
    /// running stays pending for a later poll.
    pub(crate) async fn poll_clipboard_outcome(&mut self) -> bool {
        let Some(copy) = self.clipboard_copy.take() else {
            return false;
        };
        if !copy.is_finished() {
            self.clipboard_copy = Some(copy);
            return false;
        }
        let failure = match copy.await {
            Ok(Ok(())) => return false,
            Ok(Err(error)) => error,
            Err(join_error) => join_error.to_string(),
        };
        self.state
            .status
            .message
            .set_message(format!("Clipboard copy failed: {failure}"));
        true
    }
}

// region:    --- Route

impl RuntimeCoordinator {
    /// Pin the clipboard backend before the render loop starts.
    ///
    /// A resolved mode outranks the environment: `Native` answers the pasteboard
    /// even over SSH or inside tmux, and `Osc52` answers the escape even on a local
    /// session. `Auto` keeps the environment's own choice.
    pub fn set_clipboard_mode(&mut self, mode: ClipboardMode) {
        self.clipboard_target = clipboard_target_for(mode, |name| std::env::var(name).ok());
    }
}

/// The target this process starts with: the route the environment selects, over
/// the real pasteboard and stderr.
pub(super) fn default_clipboard_target() -> ClipboardTarget {
    clipboard_target_for(ClipboardMode::Auto, |name| std::env::var(name).ok())
}

/// The target a mode and an environment select, over the real pasteboard and
/// stderr.
fn clipboard_target_for(
    mode: ClipboardMode,
    env: impl Fn(&str) -> Option<String>,
) -> ClipboardTarget {
    match resolve_clipboard_route(mode, env) {
        ClipboardRoute::Pasteboard => ClipboardTarget::Pasteboard(write_clipboard_text),
        ClipboardRoute::Osc52(frame) => ClipboardTarget::Osc52 {
            frame,
            out: write_stderr,
        },
    }
}

/// The route a mode selects over an environment.
///
/// A pinned `Native` answers the pasteboard whatever the markers say; a pinned
/// `Osc52` answers the escape, framed for the multiplexer the session runs in;
/// `Auto` is the environment's own choice.
pub(super) fn resolve_clipboard_route(
    mode: ClipboardMode,
    env: impl Fn(&str) -> Option<String>,
) -> ClipboardRoute {
    match mode {
        ClipboardMode::Auto => select_clipboard_route(env),
        ClipboardMode::Native => ClipboardRoute::Pasteboard,
        ClipboardMode::Osc52 => ClipboardRoute::Osc52(multiplexer_frame(&env)),
    }
}

/// The clipboard route an environment selects.
///
/// A session over SSH or inside tmux/screen has no pasteboard the process can
/// reach — the OS clipboard belongs to the far machine — so the copy rides the
/// terminal's own escape stream instead. A multiplexer frames the escape. With no
/// marker set the pasteboard is selected, exactly as before.
pub(super) fn select_clipboard_route(env: impl Fn(&str) -> Option<String>) -> ClipboardRoute {
    let set = |name: &str| env(name).is_some_and(|value| !value.is_empty());
    let frame = multiplexer_frame(&env);
    let remote = set("SSH_CONNECTION") || set("SSH_TTY") || set("VSCODE_IPC_HOOK_CLI");
    if remote || frame != Osc52Frame::Plain {
        ClipboardRoute::Osc52(frame)
    } else {
        ClipboardRoute::Pasteboard
    }
}

/// The frame the multiplexer the session runs in asks for: tmux's passthrough
/// outranks screen's bare DCS, and no multiplexer leaves the escape as it stands.
fn multiplexer_frame(env: &impl Fn(&str) -> Option<String>) -> Osc52Frame {
    let set = |name: &str| env(name).is_some_and(|value| !value.is_empty());
    if set("TMUX") {
        Osc52Frame::Tmux
    } else if set("STY") {
        Osc52Frame::Screen
    } else {
        Osc52Frame::Plain
    }
}

// endregion: --- Route

// region:    --- OSC 52

/// The standard base64 alphabet (RFC 4648) the OSC 52 payload uses.
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';
const ST: &str = "\u{1b}\\";

/// The escape an OSC 52 copy sends, framed for the multiplexer.
///
/// The sequence ends in BEL, not ST: some terminals honor BEL and ignore ST.
pub(super) fn osc52_sequence(text: &str, frame: Osc52Frame) -> String {
    let payload = base64_encode(text.as_bytes());
    let plain = format!("{ESC}]52;c;{payload}{BEL}");
    match frame {
        Osc52Frame::Plain => plain,
        Osc52Frame::Tmux => {
            let doubled = plain.replace(ESC, "\u{1b}\u{1b}");
            format!("{ESC}Ptmux;{doubled}{ST}")
        }
        Osc52Frame::Screen => format!("{ESC}P{plain}{ST}"),
    }
}

/// Standard-alphabet base64 of `bytes`, padded with `=`.
pub(super) fn base64_encode(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = usize::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, usize::from);
        let b2 = chunk.get(2).copied().map_or(0, usize::from);
        let triple = (b0 << 16) | (b1 << 8) | b2;
        encoded.push(char::from(BASE64_ALPHABET[(triple >> 18) & 0x3f]));
        encoded.push(char::from(BASE64_ALPHABET[(triple >> 12) & 0x3f]));
        encoded.push(match chunk.len() {
            1 => '=',
            _ => char::from(BASE64_ALPHABET[(triple >> 6) & 0x3f]),
        });
        encoded.push(match chunk.len() {
            3 => char::from(BASE64_ALPHABET[triple & 0x3f]),
            _ => '=',
        });
    }
    encoded
}

/// Writes `text` through OSC 52 to `out`, on the caller's task.
fn write_osc52(
    out: fn(&str) -> Result<(), String>,
    text: &str,
    frame: Osc52Frame,
) -> Result<(), String> {
    out(&osc52_sequence(text, frame))
}

/// The production OSC 52 output: stderr, the same handle the frame renderer
/// writes to.
fn write_stderr(escape: &str) -> Result<(), String> {
    let mut stderr = std::io::stderr();
    stderr
        .write_all(escape.as_bytes())
        .and_then(|()| stderr.flush())
        .map_err(|error| error.to_string())
}

// endregion: --- OSC 52

// region:    --- Pasteboard

/// The production clipboard writer: one blocking pasteboard write.
///
/// Only ever reached through [`RuntimeCoordinator::flush_clipboard_request`],
/// which runs it on the blocking pool — never on the loop task.
///
/// A repeat copy of what the pasteboard already holds is skipped, so a yank that
/// changed nothing does not announce itself to a clipboard manager. A pasteboard
/// whose read fails is written.
pub(super) fn write_clipboard_text(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|error| error.to_string())?;
    if let Ok(current) = clipboard.get_text()
        && clipboard_holds(&current, text)
    {
        return Ok(());
    }
    clipboard.set_text(text).map_err(|error| error.to_string())
}

/// Whether the pasteboard's text is the copy about to be written, compared with
/// line endings normalized: a platform may hand back `\r\n` for the `\n` written.
pub(super) fn clipboard_holds(current: &str, text: &str) -> bool {
    normalize_newlines(current) == normalize_newlines(text)
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

// endregion: --- Pasteboard

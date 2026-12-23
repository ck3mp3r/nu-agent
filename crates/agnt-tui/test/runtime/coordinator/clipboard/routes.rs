//! The clipboard route: the base64 encoder, the OSC 52 escapes, and the environment
//! the route is chosen from.

use super::*;

use crate::runtime::coordinator::clipboard::ClipboardMode;

/// WHEN the inline encoder runs over the known payloads, THE encoded text SHALL
/// carry the standard alphabet, the `=` padding included.
#[test]
fn test_clipboard_base64_encode_matches_known_vectors() -> Result<()> {
    // -- Setup & Fixtures: one, two, three, and four bytes, an empty payload, and a
    // row whose rail glyph is multi-byte UTF-8.
    let cases = [
        ("", ""),
        ("A", "QQ=="),
        ("ab", "YWI="),
        ("abc", "YWJj"),
        ("abcd", "YWJjZA=="),
        ("╎ line 0", "4pWOIGxpbmUgMA=="),
    ];

    // -- Exec & Check
    for (text, expected) in cases {
        assert_eq!(
            base64_encode(text.as_bytes()),
            expected,
            "the encoder must stand the standard alphabet for {text:?}"
        );
    }
    Ok(())
}

/// WHEN an OSC 52 escape is built, THE sequence SHALL end in BEL and SHALL be
/// framed for the multiplexer: a `tmux;` DCS with the inner escape doubled, or a
/// bare DCS for screen.
#[test]
fn test_clipboard_osc52_sequence_bel_terminated_and_framed() -> Result<()> {
    // -- Exec & Check
    assert_eq!(
        osc52_sequence("A", Osc52Frame::Plain),
        "\u{1b}]52;c;QQ==\u{7}",
        "the plain escape ends in BEL, not ST"
    );
    assert_eq!(
        osc52_sequence("A", Osc52Frame::Tmux),
        "\u{1b}Ptmux;\u{1b}\u{1b}]52;c;QQ==\u{7}\u{1b}\\",
        "tmux wraps the escape in a tmux; DCS and doubles the inner escape"
    );
    assert_eq!(
        osc52_sequence("A", Osc52Frame::Screen),
        "\u{1b}P\u{1b}]52;c;QQ==\u{7}\u{1b}\\",
        "screen wraps the escape in a bare DCS"
    );
    Ok(())
}

/// WHEN the chooser runs under a marker-free env, THE route SHALL be the
/// pasteboard; every marker alone SHALL flip it to OSC 52, framed by the
/// multiplexer when one is set.
#[test]
fn test_clipboard_route_selection_under_env_markers() -> Result<()> {
    // -- Setup & Fixtures: a lookup over the markers named.
    let route_with = |markers: &[(&str, &str)]| {
        select_clipboard_route(|name| {
            markers
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        })
    };

    // -- Exec & Check: no marker keeps the pasteboard.
    assert_eq!(route_with(&[]), ClipboardRoute::Pasteboard);

    // -- Exec & Check: each remote marker alone selects the plain escape.
    for marker in ["SSH_CONNECTION", "SSH_TTY", "VSCODE_IPC_HOOK_CLI"] {
        assert_eq!(
            route_with(&[(marker, "1")]),
            ClipboardRoute::Osc52(Osc52Frame::Plain),
            "{marker} alone selects OSC 52"
        );
    }

    // -- Exec & Check: each multiplexer alone frames the escape.
    assert_eq!(
        route_with(&[("TMUX", "/tmp/tmux-1000/default,1,0")]),
        ClipboardRoute::Osc52(Osc52Frame::Tmux)
    );
    assert_eq!(
        route_with(&[("STY", "1234.pts-0")]),
        ClipboardRoute::Osc52(Osc52Frame::Screen)
    );

    // -- Exec & Check: an empty marker counts as unset.
    assert_eq!(
        route_with(&[("TMUX", ""), ("SSH_TTY", "")]),
        ClipboardRoute::Pasteboard
    );

    // -- Exec & Check: the multiplexer frames an SSH session's escape too.
    assert_eq!(
        route_with(&[
            ("SSH_CONNECTION", "1 2 3 4"),
            ("TMUX", "/tmp/tmux-1000/default,1,0"),
        ]),
        ClipboardRoute::Osc52(Osc52Frame::Tmux)
    );
    Ok(())
}

/// WHEN a mode is pinned, THE route SHALL answer that backend whatever the
/// environment says; `auto` SHALL keep the environment's own choice.
#[test]
fn test_clipboard_resolve_route_honors_the_pinned_mode() -> Result<()> {
    // -- Setup & Fixtures: a lookup over the markers named.
    let route_with = |mode: ClipboardMode, markers: &[(&str, &str)]| {
        resolve_clipboard_route(mode, |name| {
            markers
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        })
    };

    // -- Exec & Check: `native` disables OSC 52 even over SSH inside tmux.
    assert_eq!(
        route_with(
            ClipboardMode::Native,
            &[
                ("SSH_CONNECTION", "1 2 3 4"),
                ("TMUX", "/tmp/tmux-1000/default,1,0"),
            ]
        ),
        ClipboardRoute::Pasteboard
    );

    // -- Exec & Check: `osc52` answers the escape on a local session too, framed
    // for the multiplexer it runs in.
    assert_eq!(
        route_with(ClipboardMode::Osc52, &[]),
        ClipboardRoute::Osc52(Osc52Frame::Plain)
    );
    assert_eq!(
        route_with(
            ClipboardMode::Osc52,
            &[("TMUX", "/tmp/tmux-1000/default,1,0")]
        ),
        ClipboardRoute::Osc52(Osc52Frame::Tmux)
    );
    assert_eq!(
        route_with(ClipboardMode::Osc52, &[("STY", "1234.pts-0")]),
        ClipboardRoute::Osc52(Osc52Frame::Screen)
    );

    // -- Exec & Check: `auto` leaves the choice to the environment.
    assert_eq!(
        route_with(ClipboardMode::Auto, &[]),
        ClipboardRoute::Pasteboard
    );
    assert_eq!(
        route_with(ClipboardMode::Auto, &[("SSH_TTY", "/dev/pts/1")]),
        ClipboardRoute::Osc52(Osc52Frame::Plain)
    );
    Ok(())
}

/// WHEN a mode name is written and read back, THE value SHALL name the same
/// mode; a name no mode answers to SHALL read as none.
#[test]
fn test_clipboard_mode_names_round_trip() -> Result<()> {
    // -- Exec & Check
    for mode in ClipboardMode::all() {
        assert_eq!(
            ClipboardMode::from_name(mode.as_name()),
            Some(mode),
            "the name {} must read back",
            mode.as_name()
        );
    }
    assert_eq!(ClipboardMode::from_name("system"), None);
    assert_eq!(ClipboardMode::default(), ClipboardMode::Auto);
    Ok(())
}

/// WHEN the pasteboard's text is compared with the copy about to be written, THE
/// comparison SHALL normalize line endings and nothing else.
#[test]
fn test_clipboard_holds_normalizes_newlines() -> Result<()> {
    // -- Exec & Check: the same rows hold, whichever line ending came back.
    assert!(clipboard_holds("row one", "row one"));
    assert!(clipboard_holds("row one\r\nrow two", "row one\nrow two"));

    // -- Exec & Check: any other difference is a new copy.
    assert!(!clipboard_holds("row one", "row two"));
    assert!(!clipboard_holds("row one\n", "row one"));
    Ok(())
}

//! The family fixtures the theme tests assert against, plus the
//! terminal-to-canonical color bridge.
//!
//! A family fixture that outgrows this file moves into its own sub-file under
//! `support/`; the hub re-exports it under the module name the tests import
//! from.

// region:    --- Modules

#[path = "support/dracula.rs"]
mod dracula;

#[path = "support/one_dark.rs"]
mod one_dark;

pub(super) use dracula::DraculaPalette;
pub(super) use one_dark::{OneDarkPalette, OneLightPalette};

// endregion: --- Modules

use ratatui::style::Color;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

pub(super) const MOCHA_RED: Color = Color::Rgb(243, 139, 168);
pub(super) const MOCHA_YELLOW: Color = Color::Rgb(249, 226, 175);
pub(super) const MOCHA_GREEN: Color = Color::Rgb(166, 227, 161);
pub(super) const MOCHA_BLUE: Color = Color::Rgb(137, 180, 250);
pub(super) const MOCHA_SAPPHIRE: Color = Color::Rgb(116, 199, 236);
pub(super) const MOCHA_LAVENDER: Color = Color::Rgb(180, 190, 254);
pub(super) const MOCHA_MAUVE: Color = Color::Rgb(203, 166, 247);
pub(super) const MOCHA_PEACH: Color = Color::Rgb(250, 179, 135);
pub(super) const MOCHA_OVERLAY0: Color = Color::Rgb(108, 112, 134);
pub(super) const MOCHA_OVERLAY1: Color = Color::Rgb(127, 132, 156);
pub(super) const MOCHA_OVERLAY2: Color = Color::Rgb(147, 153, 178);
pub(super) const MOCHA_SKY: Color = Color::Rgb(137, 220, 235);
pub(super) const MOCHA_SUBTEXT0: Color = Color::Rgb(166, 173, 200);
pub(super) const MOCHA_TEXT: Color = Color::Rgb(205, 214, 244);

/// The official Catppuccin values, pinned here as the golden expectation.
///
/// The fixture is the test's own record of the palette spec, independent of the
/// crate that now supplies the values: the theme is asserted against it, never
/// against itself.
///
/// One deviation is deliberate: `surface0` carries the hand-darkened shade the
/// theme paints (its user-turn surface), not the flavor's official `surface0`.
/// Do not "fix" it back to the official constant — the golden test pins that
/// shade on purpose.
pub(super) struct CatppuccinPalette {
    pub rosewater: Color,
    pub flamingo: Color,
    pub pink: Color,
    pub mauve: Color,
    pub red: Color,
    pub maroon: Color,
    pub peach: Color,
    pub yellow: Color,
    pub green: Color,
    pub teal: Color,
    pub sky: Color,
    pub sapphire: Color,
    pub blue: Color,
    pub lavender: Color,
    pub text: Color,
    pub subtext0: Color,
    pub subtext1: Color,
    pub overlay0: Color,
    pub overlay1: Color,
    pub overlay2: Color,
    pub surface0: Color,
    pub surface1: Color,
    pub surface2: Color,
    pub base: Color,
    pub mantle: Color,
    pub crust: Color,
}

impl CatppuccinPalette {
    pub const fn mocha() -> Self {
        Self {
            rosewater: Color::Rgb(245, 224, 220),
            flamingo: Color::Rgb(242, 205, 205),
            pink: Color::Rgb(245, 194, 231),
            mauve: Color::Rgb(203, 166, 247),
            red: Color::Rgb(243, 139, 168),
            maroon: Color::Rgb(235, 160, 172),
            peach: Color::Rgb(250, 179, 135),
            yellow: Color::Rgb(249, 226, 175),
            green: Color::Rgb(166, 227, 161),
            teal: Color::Rgb(148, 226, 213),
            sky: Color::Rgb(137, 220, 235),
            sapphire: Color::Rgb(116, 199, 236),
            blue: Color::Rgb(137, 180, 250),
            lavender: Color::Rgb(180, 190, 254),
            text: Color::Rgb(205, 214, 244),
            subtext0: Color::Rgb(166, 173, 200),
            subtext1: Color::Rgb(186, 194, 222),
            overlay0: Color::Rgb(108, 112, 134),
            overlay1: Color::Rgb(127, 132, 156),
            overlay2: Color::Rgb(147, 153, 178),
            surface0: Color::Rgb(43, 44, 61),
            surface1: Color::Rgb(69, 71, 90),
            surface2: Color::Rgb(88, 91, 112),
            base: Color::Rgb(30, 30, 46),
            mantle: Color::Rgb(24, 24, 37),
            crust: Color::Rgb(17, 17, 27),
        }
    }

    pub const fn latte() -> Self {
        Self {
            rosewater: Color::Rgb(220, 138, 120),
            flamingo: Color::Rgb(221, 120, 120),
            pink: Color::Rgb(234, 118, 203),
            mauve: Color::Rgb(136, 57, 239),
            red: Color::Rgb(210, 15, 57),
            maroon: Color::Rgb(230, 69, 83),
            peach: Color::Rgb(254, 100, 11),
            yellow: Color::Rgb(223, 142, 29),
            green: Color::Rgb(64, 160, 43),
            teal: Color::Rgb(23, 146, 153),
            sky: Color::Rgb(4, 165, 229),
            sapphire: Color::Rgb(32, 159, 181),
            blue: Color::Rgb(30, 102, 245),
            lavender: Color::Rgb(114, 135, 253),
            text: Color::Rgb(76, 79, 105),
            subtext0: Color::Rgb(108, 111, 133),
            subtext1: Color::Rgb(92, 95, 119),
            overlay0: Color::Rgb(156, 160, 176),
            overlay1: Color::Rgb(140, 143, 161),
            overlay2: Color::Rgb(124, 127, 147),
            surface0: Color::Rgb(196, 200, 212),
            surface1: Color::Rgb(188, 192, 204),
            surface2: Color::Rgb(172, 176, 190),
            base: Color::Rgb(239, 241, 245),
            mantle: Color::Rgb(230, 233, 239),
            crust: Color::Rgb(220, 224, 232),
        }
    }

    pub const fn frappe() -> Self {
        Self {
            rosewater: Color::Rgb(242, 213, 207),
            flamingo: Color::Rgb(238, 190, 190),
            pink: Color::Rgb(244, 184, 228),
            mauve: Color::Rgb(202, 158, 230),
            red: Color::Rgb(231, 130, 132),
            maroon: Color::Rgb(234, 153, 156),
            peach: Color::Rgb(239, 159, 118),
            yellow: Color::Rgb(229, 200, 144),
            green: Color::Rgb(166, 209, 137),
            teal: Color::Rgb(129, 200, 190),
            sky: Color::Rgb(153, 209, 219),
            sapphire: Color::Rgb(133, 193, 220),
            blue: Color::Rgb(140, 170, 238),
            lavender: Color::Rgb(186, 187, 241),
            text: Color::Rgb(198, 208, 245),
            subtext0: Color::Rgb(165, 173, 206),
            subtext1: Color::Rgb(181, 191, 226),
            overlay0: Color::Rgb(115, 121, 148),
            overlay1: Color::Rgb(131, 139, 167),
            overlay2: Color::Rgb(148, 156, 187),
            surface0: Color::Rgb(59, 63, 82),
            surface1: Color::Rgb(81, 87, 109),
            surface2: Color::Rgb(98, 104, 128),
            base: Color::Rgb(48, 52, 70),
            mantle: Color::Rgb(41, 44, 60),
            crust: Color::Rgb(35, 38, 52),
        }
    }

    pub const fn macchiato() -> Self {
        Self {
            rosewater: Color::Rgb(244, 219, 214),
            flamingo: Color::Rgb(240, 198, 198),
            pink: Color::Rgb(245, 189, 230),
            mauve: Color::Rgb(198, 160, 246),
            red: Color::Rgb(237, 135, 150),
            maroon: Color::Rgb(238, 153, 160),
            peach: Color::Rgb(245, 169, 127),
            yellow: Color::Rgb(238, 212, 159),
            green: Color::Rgb(166, 218, 149),
            teal: Color::Rgb(139, 213, 202),
            sky: Color::Rgb(145, 215, 227),
            sapphire: Color::Rgb(125, 196, 228),
            blue: Color::Rgb(138, 173, 244),
            lavender: Color::Rgb(183, 189, 248),
            text: Color::Rgb(202, 211, 245),
            subtext0: Color::Rgb(165, 173, 203),
            subtext1: Color::Rgb(184, 192, 224),
            overlay0: Color::Rgb(110, 115, 141),
            overlay1: Color::Rgb(128, 135, 162),
            overlay2: Color::Rgb(147, 154, 183),
            surface0: Color::Rgb(48, 52, 72),
            surface1: Color::Rgb(73, 77, 100),
            surface2: Color::Rgb(91, 96, 120),
            base: Color::Rgb(36, 39, 58),
            mantle: Color::Rgb(30, 32, 48),
            crust: Color::Rgb(24, 25, 38),
        }
    }
}

/// The official Nord values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the Nord specification from
/// nordtheme.com, independent of the crate that supplies the values. The
/// unallocated mid Snow Storm tone (`nord5`) is not a field: no palette slot
/// sits at that lightness, so nothing could assert it.
pub(super) struct NordPalette {
    pub nord0: Color,
    pub nord1: Color,
    pub nord2: Color,
    pub nord3: Color,
    pub nord4: Color,
    pub nord6: Color,
    pub nord7: Color,
    pub nord8: Color,
    pub nord9: Color,
    pub nord10: Color,
    pub nord11: Color,
    pub nord12: Color,
    pub nord13: Color,
    pub nord14: Color,
    pub nord15: Color,
}

impl NordPalette {
    pub const fn nord() -> Self {
        Self {
            nord0: Color::Rgb(0x2e, 0x34, 0x40),
            nord1: Color::Rgb(0x3b, 0x42, 0x52),
            nord2: Color::Rgb(0x43, 0x4c, 0x5e),
            nord3: Color::Rgb(0x4c, 0x56, 0x6a),
            nord4: Color::Rgb(0xd8, 0xde, 0xe9),
            nord6: Color::Rgb(0xec, 0xef, 0xf4),
            nord7: Color::Rgb(0x8f, 0xbc, 0xbb),
            nord8: Color::Rgb(0x88, 0xc0, 0xd0),
            nord9: Color::Rgb(0x81, 0xa1, 0xc1),
            nord10: Color::Rgb(0x5e, 0x81, 0xac),
            nord11: Color::Rgb(0xbf, 0x61, 0x6a),
            nord12: Color::Rgb(0xd0, 0x87, 0x70),
            nord13: Color::Rgb(0xeb, 0xcb, 0x8b),
            nord14: Color::Rgb(0xa3, 0xbe, 0x8c),
            nord15: Color::Rgb(0xb4, 0x8e, 0xad),
        }
    }
}

/// The official Gruvbox values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the gruvbox specification from
/// morhetz/gruvbox, independent of the crate that supplies the values. Gruvbox
/// spells each hue twice — a bright column for the dark themes, a neutral one
/// for the light themes — so the two constructors differ in the hue fields and
/// share the neutrals.
///
/// The mid Warm Gray tone (`light3`) is not a field: no palette slot sits at
/// that lightness in either mode, so nothing could assert it.
pub(super) struct GruvboxPalette {
    pub dark0: Color,
    pub dark1: Color,
    pub dark2: Color,
    pub dark3: Color,
    pub dark4: Color,
    pub gray: Color,
    pub light0: Color,
    pub light1: Color,
    pub light2: Color,
    pub light4: Color,
    pub red: Color,
    pub green: Color,
    pub yellow: Color,
    pub blue: Color,
    pub orange: Color,
    pub purple: Color,
    pub aqua: Color,
    pub violet: Color,
}

impl GruvboxPalette {
    pub const fn gruvbox_dark() -> Self {
        Self {
            dark0: Color::Rgb(0x28, 0x28, 0x28),
            dark1: Color::Rgb(0x3c, 0x38, 0x36),
            dark2: Color::Rgb(0x50, 0x49, 0x45),
            dark3: Color::Rgb(0x66, 0x5c, 0x54),
            dark4: Color::Rgb(0x7c, 0x6f, 0x64),
            gray: Color::Rgb(0x92, 0x83, 0x74),
            light0: Color::Rgb(0xfb, 0xf1, 0xc7),
            light1: Color::Rgb(0xeb, 0xdb, 0xb2),
            light2: Color::Rgb(0xd5, 0xc4, 0xa1),
            light4: Color::Rgb(0xa8, 0x99, 0x84),
            red: Color::Rgb(0xfb, 0x49, 0x34),
            green: Color::Rgb(0xb8, 0xbb, 0x26),
            yellow: Color::Rgb(0xfa, 0xbd, 0x2f),
            blue: Color::Rgb(0x83, 0xa5, 0x98),
            orange: Color::Rgb(0xfe, 0x80, 0x19),
            purple: Color::Rgb(0xd3, 0x86, 0x9b),
            aqua: Color::Rgb(0x8e, 0xc0, 0x7c),
            violet: Color::Rgb(0xb1, 0x62, 0x86),
        }
    }

    pub const fn gruvbox_light() -> Self {
        Self {
            dark0: Color::Rgb(0x28, 0x28, 0x28),
            dark1: Color::Rgb(0x3c, 0x38, 0x36),
            dark2: Color::Rgb(0x50, 0x49, 0x45),
            dark3: Color::Rgb(0x66, 0x5c, 0x54),
            dark4: Color::Rgb(0x7c, 0x6f, 0x64),
            gray: Color::Rgb(0x92, 0x83, 0x74),
            light0: Color::Rgb(0xfb, 0xf1, 0xc7),
            light1: Color::Rgb(0xeb, 0xdb, 0xb2),
            light2: Color::Rgb(0xd5, 0xc4, 0xa1),
            light4: Color::Rgb(0xa8, 0x99, 0x84),
            red: Color::Rgb(0x9d, 0x00, 0x06),
            green: Color::Rgb(0x79, 0x74, 0x0e),
            yellow: Color::Rgb(0xb5, 0x76, 0x14),
            blue: Color::Rgb(0x07, 0x66, 0x78),
            orange: Color::Rgb(0xaf, 0x3a, 0x03),
            purple: Color::Rgb(0x8f, 0x3f, 0x71),
            aqua: Color::Rgb(0x42, 0x7b, 0x58),
            violet: Color::Rgb(0xb1, 0x62, 0x86),
        }
    }
}

/// The official Solarized values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the Solarized specification from
/// ethanschoonover.com/solarized, independent of the crate that supplies the
/// values. Solarized is one sixteen-tone palette: the eight hues keep their
/// value in both modes, and the gray ladder flips. Both constructors therefore
/// read the same tones; each one uses only its own mode's end of the ladder.
pub(super) struct SolarizedPalette {
    pub base03: Color,
    pub base02: Color,
    pub base01: Color,
    pub base00: Color,
    pub base0: Color,
    pub base1: Color,
    pub base2: Color,
    pub base3: Color,
    pub yellow: Color,
    pub orange: Color,
    pub red: Color,
    pub magenta: Color,
    pub violet: Color,
    pub blue: Color,
    pub cyan: Color,
    pub green: Color,
}

impl SolarizedPalette {
    pub const fn solarized_dark() -> Self {
        Self {
            base03: Color::Rgb(0x00, 0x2b, 0x36),
            base02: Color::Rgb(0x07, 0x36, 0x42),
            base01: Color::Rgb(0x58, 0x6e, 0x75),
            base00: Color::Rgb(0x65, 0x7b, 0x83),
            base0: Color::Rgb(0x83, 0x94, 0x96),
            base1: Color::Rgb(0x93, 0xa1, 0xa1),
            base2: Color::Rgb(0xee, 0xe8, 0xd5),
            base3: Color::Rgb(0xfd, 0xf6, 0xe3),
            yellow: Color::Rgb(0xb5, 0x89, 0x00),
            orange: Color::Rgb(0xcb, 0x4b, 0x16),
            red: Color::Rgb(0xdc, 0x32, 0x2f),
            magenta: Color::Rgb(0xd3, 0x36, 0x82),
            violet: Color::Rgb(0x6c, 0x71, 0xc4),
            blue: Color::Rgb(0x26, 0x8b, 0xd2),
            cyan: Color::Rgb(0x2a, 0xa1, 0x98),
            green: Color::Rgb(0x85, 0x99, 0x00),
        }
    }

    pub const fn solarized_light() -> Self {
        Self {
            base03: Color::Rgb(0x00, 0x2b, 0x36),
            base02: Color::Rgb(0x07, 0x36, 0x42),
            base01: Color::Rgb(0x58, 0x6e, 0x75),
            base00: Color::Rgb(0x65, 0x7b, 0x83),
            base0: Color::Rgb(0x83, 0x94, 0x96),
            base1: Color::Rgb(0x93, 0xa1, 0xa1),
            base2: Color::Rgb(0xee, 0xe8, 0xd5),
            base3: Color::Rgb(0xfd, 0xf6, 0xe3),
            yellow: Color::Rgb(0xb5, 0x89, 0x00),
            orange: Color::Rgb(0xcb, 0x4b, 0x16),
            red: Color::Rgb(0xdc, 0x32, 0x2f),
            magenta: Color::Rgb(0xd3, 0x36, 0x82),
            violet: Color::Rgb(0x6c, 0x71, 0xc4),
            blue: Color::Rgb(0x26, 0x8b, 0xd2),
            cyan: Color::Rgb(0x2a, 0xa1, 0x98),
            green: Color::Rgb(0x85, 0x99, 0x00),
        }
    }
}

/// The official Tokyo Night values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the Tokyo Night columns, independent
/// of the crate that supplies the values. Night and Storm share one hue
/// column and differ only in the pane base; Day is the light column.
pub(super) struct TokyoNightPalette {
    pub bg: Color,
    pub bg_highlight: Color,
    pub fg: Color,
    pub fg_dark: Color,
    pub comment: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub green: Color,
    pub teal: Color,
    pub cyan: Color,
    pub blue: Color,
    pub magenta: Color,
    pub purple: Color,
}

impl TokyoNightPalette {
    pub const fn tokyo_night() -> Self {
        Self {
            bg: Color::Rgb(0x1a, 0x1b, 0x26),
            ..Self::night_column()
        }
    }

    pub const fn tokyo_night_storm() -> Self {
        Self {
            bg: Color::Rgb(0x24, 0x28, 0x3b),
            ..Self::night_column()
        }
    }

    pub const fn tokyo_night_day() -> Self {
        Self {
            bg: Color::Rgb(0xe1, 0xe2, 0xe7),
            bg_highlight: Color::Rgb(0xc4, 0xc8, 0xda),
            fg: Color::Rgb(0x37, 0x60, 0xbf),
            fg_dark: Color::Rgb(0x61, 0x72, 0xb0),
            comment: Color::Rgb(0x84, 0x8c, 0xb5),
            red: Color::Rgb(0xf5, 0x2a, 0x65),
            orange: Color::Rgb(0xb1, 0x5c, 0x00),
            yellow: Color::Rgb(0x8c, 0x6c, 0x3e),
            green: Color::Rgb(0x58, 0x75, 0x39),
            teal: Color::Rgb(0x11, 0x8c, 0x74),
            cyan: Color::Rgb(0x00, 0x71, 0x97),
            blue: Color::Rgb(0x2e, 0x7d, 0xe9),
            magenta: Color::Rgb(0x98, 0x54, 0xf1),
            purple: Color::Rgb(0x78, 0x47, 0xbd),
        }
    }

    const fn night_column() -> Self {
        Self {
            bg: Color::Rgb(0x1a, 0x1b, 0x26),
            bg_highlight: Color::Rgb(0x29, 0x2e, 0x42),
            fg: Color::Rgb(0xc0, 0xca, 0xf5),
            fg_dark: Color::Rgb(0xa9, 0xb1, 0xd6),
            comment: Color::Rgb(0x56, 0x5f, 0x89),
            red: Color::Rgb(0xf7, 0x76, 0x8e),
            orange: Color::Rgb(0xff, 0x9e, 0x64),
            yellow: Color::Rgb(0xe0, 0xaf, 0x68),
            green: Color::Rgb(0x9e, 0xce, 0x6a),
            teal: Color::Rgb(0x1a, 0xbc, 0x9c),
            cyan: Color::Rgb(0x7d, 0xcf, 0xff),
            blue: Color::Rgb(0x7a, 0xa2, 0xf7),
            magenta: Color::Rgb(0xbb, 0x9a, 0xf7),
            purple: Color::Rgb(0x9d, 0x7c, 0xd8),
        }
    }
}

/// A terminal color as the canonical palette color it names. A fixture entry
/// that names no RGB color resolves to black, which no palette slot holds: the
/// assertion fails rather than passing by accident.
pub(super) fn canonical(color: Color) -> agnt_render::Color {
    match color {
        Color::Rgb(r, g, b) => crate::test_support::rgb(r, g, b),
        _ => crate::test_support::rgb(0, 0, 0),
    }
}

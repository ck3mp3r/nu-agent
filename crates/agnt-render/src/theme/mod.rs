//! Backend-neutral theme: the canonical palette and the neutral surfaces every
//! backend derives from it, no terminal library.
//!
//! A palette family fills [`Palette`] once. Each backend then maps the same
//! generic slots onto its own style vocabulary: the TUI onto terminal styles,
//! the TTY onto ANSI escapes, the plain backend onto nothing. [`Theme`] is the
//! coarse neutral view the render widgets paint with.

use catppuccin::{Color as FlavorColor, Flavor, FlavorName};

// region:    --- Modules

mod dracula;
mod gruvbox;
mod nord;
mod one_dark;
mod solarized;
mod tokyonight;

use dracula::dracula;
use gruvbox::{gruvbox_dark, gruvbox_light};
use nord::nord;
use one_dark::{one_dark, one_light};
use solarized::{solarized_dark, solarized_light};
use tokyonight::{TOKYO_NIGHT_BG, TOKYO_NIGHT_STORM_BG, tokyo_night, tokyo_night_day};

// endregion: --- Modules

// region:    --- Types

/// An RGB color. Backend-neutral on purpose: the render layer never names a
/// terminal library's color type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// A dimmed line-level tint of `self` over `base`: on a dark base the color
    /// is scaled down to a saturated, low-luminance background; on a light base
    /// it is blended toward white so the tint stays light. Either way the
    /// syntax foreground colours remain readable on top.
    fn tint_over(self, base: Color) -> Color {
        let base_luma =
            (u32::from(base.r) * 299 + u32::from(base.g) * 587 + u32::from(base.b) * 114) / 1000;
        if base_luma < 128 {
            let scale = |channel: u8| ((u32::from(channel) * 20) / 100) as u8;
            Self::rgb(scale(self.r), scale(self.g), scale(self.b))
        } else {
            let blend = |channel: u8| ((u32::from(channel) * 22 + 255 * 78) / 100) as u8;
            Self::rgb(blend(self.r), blend(self.g), blend(self.b))
        }
    }
}

/// The markdown element colors: headings, links, and the code-span syntax
/// palette. One record, because every markdown surface resolves through one
/// vocabulary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Markdown {
    /// Heading colors by level: index 0 is the generic heading style, indices
    /// 1..=6 the per-level styles.
    pub heading: [Color; 7],
    pub link: Color,
    pub link_url: Color,
    pub quote: Color,
    pub list_marker: Color,
    /// Emphasis `MdBold`/`MdItalic`/`MdBoldItalic`; the arms add the weight.
    pub emphasis: Color,
    pub inline_code: Color,
    pub code_keyword: Color,
    pub code_type: Color,
    pub code_function: Color,
    pub code_variable: Color,
    pub code_constant: Color,
    pub code_string: Color,
    pub code_number: Color,
    pub code_operator: Color,
    pub code_punctuation: Color,
    pub code_comment: Color,
}

/// The canonical palette: the single source every backend derives its own
/// vocabulary from.
///
/// The slots are generic, not a family's own names. A family source fills this
/// record once, so no backend ever learns which family it is painting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Pane background.
    pub bg: Color,
    /// Body text.
    pub fg: Color,
    /// Secondary text: meta, labels, muted spans.
    pub muted: Color,
    /// The faintest marks: separators, the idle and cancelled status.
    pub faint: Color,
    /// Quiet notice text and the picker's section titles.
    pub subtle: Color,
    /// The user-turn and code-block surface.
    pub surface: Color,
    /// A raised surface: selection and highlight bands.
    pub surface_alt: Color,
    /// Focus and the running mark.
    pub accent: Color,
    /// The informational accent: input prompt and the user lane marker.
    pub info: Color,
    /// Success text: the done mark.
    pub success: Color,
    /// Warning text: the system banner.
    pub warning: Color,
    /// Failure text: the failed mark.
    pub error: Color,
    /// The user lane's marker.
    pub user: Color,
    /// The assistant lane's marker.
    pub assistant: Color,
    /// The tool lane's marker.
    pub tool: Color,
    /// Markdown element colors, the syntax channels included.
    pub markdown: Markdown,
    /// Line-level diff surfaces: dimmed tints of the success and error slots
    /// that keep the syntax foreground readable on top, plus the optional
    /// context surface.
    pub diff_add: Color,
    pub diff_remove: Color,
    pub diff_context: Option<Color>,
}

/// Semantic surfaces a backend maps to its own styles. The default is a black
/// monochrome theme; backends that paint color take a resolved theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Theme {
    /// Pane background.
    pub base: Color,
    /// Body text.
    pub text: Color,
    /// Secondary text: meta, labels, muted spans.
    pub muted: Color,
    /// Idle marks: queued and cancelled status, the muted uncrossed glyph.
    pub idle: Color,
    /// Accent: the tool lane marker.
    pub accent: Color,
    /// Focus: the branch a session works on, a picker's chosen row, and the frame
    /// of the block that takes the keys.
    pub focus: Color,
    /// The unfocused chrome ink: the rules and sides of a frame whose block does
    /// not take the keys, and the meta text a surface paints beside such a block.
    pub subtle_meta: Color,
    /// The user lane's marker accent.
    pub user_accent: Color,
    /// The assistant lane's marker and the agent a session runs as.
    pub assistant: Color,
    /// The separator between two named facts.
    pub separator: Color,
    /// Running status mark.
    pub running: Color,
    /// Success text: the done mark and added diff glyphs.
    pub success: Color,
    /// Failure text: the failed mark and removed diff glyphs.
    pub error: Color,
    /// User-turn surface.
    pub user_surface: Color,
    /// Code and diff surface.
    pub code_surface: Color,
    /// Notice text.
    pub notice: Color,
    /// Banner text.
    pub banner: Color,
    /// Added-line diff surface.
    pub diff_add_bg: Color,
    /// Removed-line diff surface.
    pub diff_remove_bg: Color,
    /// Markdown element colors.
    pub markdown: Markdown,
}

// endregion: --- Types

// region:    --- ThemeName

/// A selectable theme: a palette family's flavor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeName {
    #[default]
    CatppuccinMocha,
    CatppuccinLatte,
    CatppuccinFrappe,
    CatppuccinMacchiato,
    Nord,
    GruvboxDark,
    GruvboxLight,
    SolarizedDark,
    SolarizedLight,
    TokyoNight,
    TokyoNightStorm,
    TokyoNightDay,
    Dracula,
    OneDark,
    OneLight,
}

/// The palette source a theme name resolves through: every variant carries the
/// source its palette fills from, so resolution names each one and no arm falls
/// through to a default.
enum Family {
    Catppuccin(&'static Flavor),
    Nord,
    GruvboxDark,
    GruvboxLight,
    SolarizedDark,
    SolarizedLight,
    TokyoNight,
    TokyoNightStorm,
    TokyoNightDay,
    Dracula,
    OneDark,
    OneLight,
}

impl ThemeName {
    /// The canonical palette this name resolves to.
    pub fn resolve(&self) -> Palette {
        match self.family() {
            Family::Catppuccin(flavor) => Palette::from(flavor),
            Family::Nord => nord(),
            Family::GruvboxDark => gruvbox_dark(),
            Family::GruvboxLight => gruvbox_light(),
            Family::SolarizedDark => solarized_dark(),
            Family::SolarizedLight => solarized_light(),
            Family::TokyoNight => tokyo_night(TOKYO_NIGHT_BG),
            Family::TokyoNightStorm => tokyo_night(TOKYO_NIGHT_STORM_BG),
            Family::TokyoNightDay => tokyo_night_day(),
            Family::Dracula => dracula(),
            Family::OneDark => one_dark(),
            Family::OneLight => one_light(),
        }
    }

    /// Every theme name, in picker order.
    pub fn all() -> [ThemeName; 15] {
        [
            ThemeName::CatppuccinMocha,
            ThemeName::CatppuccinLatte,
            ThemeName::CatppuccinFrappe,
            ThemeName::CatppuccinMacchiato,
            ThemeName::Nord,
            ThemeName::GruvboxDark,
            ThemeName::GruvboxLight,
            ThemeName::SolarizedDark,
            ThemeName::SolarizedLight,
            ThemeName::TokyoNight,
            ThemeName::TokyoNightStorm,
            ThemeName::TokyoNightDay,
            ThemeName::Dracula,
            ThemeName::OneDark,
            ThemeName::OneLight,
        ]
    }

    /// The name a config value, a flag, or a persisted preference spells, in
    /// either its Debug or its kebab-case form.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "CatppuccinMocha" | "catppuccin-mocha" => Some(Self::CatppuccinMocha),
            "CatppuccinLatte" | "catppuccin-latte" => Some(Self::CatppuccinLatte),
            "CatppuccinFrappe" | "catppuccin-frappe" => Some(Self::CatppuccinFrappe),
            "CatppuccinMacchiato" | "catppuccin-macchiato" => Some(Self::CatppuccinMacchiato),
            "Nord" | "nord" => Some(Self::Nord),
            "GruvboxDark" | "gruvbox-dark" => Some(Self::GruvboxDark),
            "GruvboxLight" | "gruvbox-light" => Some(Self::GruvboxLight),
            "SolarizedDark" | "solarized-dark" => Some(Self::SolarizedDark),
            "SolarizedLight" | "solarized-light" => Some(Self::SolarizedLight),
            "TokyoNight" | "tokyo-night" => Some(Self::TokyoNight),
            "TokyoNightStorm" | "tokyo-night-storm" => Some(Self::TokyoNightStorm),
            "TokyoNightDay" | "tokyo-night-day" => Some(Self::TokyoNightDay),
            "Dracula" | "dracula" => Some(Self::Dracula),
            "OneDark" | "one-dark" => Some(Self::OneDark),
            "OneLight" | "one-light" => Some(Self::OneLight),
            _ => None,
        }
    }

    /// The canonical kebab-case name used in config.toml, the `--theme` flag,
    /// and the persisted preference file.
    pub fn kebab_name(&self) -> &'static str {
        match self {
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::CatppuccinLatte => "catppuccin-latte",
            Self::CatppuccinFrappe => "catppuccin-frappe",
            Self::CatppuccinMacchiato => "catppuccin-macchiato",
            Self::Nord => "nord",
            Self::GruvboxDark => "gruvbox-dark",
            Self::GruvboxLight => "gruvbox-light",
            Self::SolarizedDark => "solarized-dark",
            Self::SolarizedLight => "solarized-light",
            Self::TokyoNight => "tokyo-night",
            Self::TokyoNightStorm => "tokyo-night-storm",
            Self::TokyoNightDay => "tokyo-night-day",
            Self::Dracula => "dracula",
            Self::OneDark => "one-dark",
            Self::OneLight => "one-light",
        }
    }

    /// The name a picker draws for this theme: the canonical name with every word
    /// capitalized, so a row reads as the theme's title and a confirm writes back
    /// [`ThemeName::kebab_name`].
    pub fn display_name(&self) -> String {
        self.kebab_name()
            .split('-')
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<String>>()
            .join(" ")
    }

    /// The palette source this name resolves through.
    fn family(&self) -> Family {
        match self {
            Self::CatppuccinMocha => Family::Catppuccin(&catppuccin::PALETTE.mocha),
            Self::CatppuccinLatte => Family::Catppuccin(&catppuccin::PALETTE.latte),
            Self::CatppuccinFrappe => Family::Catppuccin(&catppuccin::PALETTE.frappe),
            Self::CatppuccinMacchiato => Family::Catppuccin(&catppuccin::PALETTE.macchiato),
            Self::Nord => Family::Nord,
            Self::GruvboxDark => Family::GruvboxDark,
            Self::GruvboxLight => Family::GruvboxLight,
            Self::SolarizedDark => Family::SolarizedDark,
            Self::SolarizedLight => Family::SolarizedLight,
            Self::TokyoNight => Family::TokyoNight,
            Self::TokyoNightStorm => Family::TokyoNightStorm,
            Self::TokyoNightDay => Family::TokyoNightDay,
            Self::Dracula => Family::Dracula,
            Self::OneDark => Family::OneDark,
            Self::OneLight => Family::OneLight,
        }
    }
}

// endregion: --- ThemeName

// region:    --- Conversions

/// The canonical palette a Catppuccin flavor fills: the first palette family.
/// Every slot here is a generic semantic name; the flavor's own names end at
/// this impl.
impl From<&Flavor> for Palette {
    fn from(flavor: &Flavor) -> Self {
        let colors = &flavor.colors;
        let bg = Color::from(&colors.base);
        let success = Color::from(&colors.green);
        let error = Color::from(&colors.red);
        Self {
            bg,
            fg: Color::from(&colors.text),
            muted: Color::from(&colors.overlay1),
            faint: Color::from(&colors.overlay0),
            subtle: Color::from(&colors.subtext0),
            surface: surface_shade(flavor),
            surface_alt: Color::from(&colors.surface1),
            accent: Color::from(&colors.sapphire),
            info: Color::from(&colors.blue),
            success,
            warning: Color::from(&colors.yellow),
            error,
            user: Color::from(&colors.lavender),
            assistant: Color::from(&colors.lavender),
            tool: Color::from(&colors.mauve),
            markdown: Markdown {
                heading: [
                    Color::from(&colors.blue),
                    Color::from(&colors.red),
                    Color::from(&colors.peach),
                    Color::from(&colors.yellow),
                    Color::from(&colors.green),
                    Color::from(&colors.sapphire),
                    Color::from(&colors.lavender),
                ],
                link: Color::from(&colors.lavender),
                link_url: Color::from(&colors.blue),
                quote: Color::from(&colors.pink),
                list_marker: Color::from(&colors.teal),
                emphasis: Color::from(&colors.red),
                inline_code: Color::from(&colors.green),
                code_keyword: Color::from(&colors.mauve),
                code_type: Color::from(&colors.yellow),
                code_function: Color::from(&colors.blue),
                code_variable: Color::from(&colors.text),
                code_constant: Color::from(&colors.peach),
                code_string: Color::from(&colors.green),
                code_number: Color::from(&colors.peach),
                code_operator: Color::from(&colors.sky),
                code_punctuation: Color::from(&colors.overlay2),
                code_comment: Color::from(&colors.overlay2),
            },
            diff_add: success.tint_over(bg),
            diff_remove: error.tint_over(bg),
            diff_context: None,
        }
    }
}

/// A color a family names, as the canonical color it fills.
impl From<&FlavorColor> for Color {
    fn from(color: &FlavorColor) -> Self {
        Self::rgb(color.rgb.r, color.rgb.g, color.rgb.b)
    }
}

/// The neutral view of the canonical palette: the coarse surfaces the render
/// widgets paint with, each read from the slot that carries it.
impl From<&Palette> for Theme {
    fn from(palette: &Palette) -> Self {
        Self {
            base: palette.bg,
            text: palette.fg,
            muted: palette.muted,
            idle: palette.faint,
            accent: palette.tool,
            focus: palette.accent,
            subtle_meta: palette.muted,
            user_accent: palette.info,
            assistant: palette.assistant,
            separator: palette.faint,
            running: palette.accent,
            success: palette.success,
            error: palette.error,
            user_surface: palette.surface,
            code_surface: palette.surface,
            notice: palette.subtle,
            banner: palette.warning,
            diff_add_bg: palette.diff_add,
            diff_remove_bg: palette.diff_remove,
            markdown: palette.markdown,
        }
    }
}

// endregion: --- Conversions

// region:    --- Support

/// The user-turn and code surface a flavor paints.
///
/// Not the flavor's own `surface0`: that shade sits too close to the pane base
/// for a user prompt to part from the background, so each flavor keeps the
/// shade this theme has always painted — `surface0` pulled toward its base by
/// roughly three percent of lightness. The values live here, once per flavor,
/// because no single blend reproduces all four.
fn surface_shade(flavor: &Flavor) -> Color {
    match flavor.name {
        FlavorName::Mocha => Color::rgb(43, 44, 61),
        FlavorName::Latte => Color::rgb(196, 200, 212),
        FlavorName::Frappe => Color::rgb(59, 63, 82),
        FlavorName::Macchiato => Color::rgb(48, 52, 72),
    }
}

// endregion: --- Support

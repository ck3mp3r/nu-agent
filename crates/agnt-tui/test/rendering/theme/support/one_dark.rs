use ratatui::style::Color;

/// The published One Dark values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the One Dark set from
/// atom/one-dark-syntax, independent of the crate that supplies the values. The
/// set names its hues by number, so each field takes the tone that carries the
/// role. The selection field is the published `syntax-selection-color`: the base
/// lightened by ten percent.
///
/// The set labels two of its tones "orange": the `yellow` field takes the
/// lighter one (`hue-6-2`) and the `orange` field the darker one (`hue-6`). No
/// slot sits on the set's second red, so the fixture carries no field for it.
pub(crate) struct OneDarkPalette {
    pub bg: Color,
    pub fg: Color,
    pub selection: Color,
    pub comment: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub green: Color,
    pub blue: Color,
    pub violet: Color,
    pub cyan: Color,
}

impl OneDarkPalette {
    pub const fn one_dark() -> Self {
        Self {
            bg: Color::Rgb(0x28, 0x2c, 0x34),
            fg: Color::Rgb(0xab, 0xb2, 0xbf),
            selection: Color::Rgb(0x3e, 0x44, 0x51),
            comment: Color::Rgb(0x5c, 0x63, 0x70),
            red: Color::Rgb(0xe0, 0x6c, 0x75),
            orange: Color::Rgb(0xd1, 0x9a, 0x66),
            yellow: Color::Rgb(0xe5, 0xc0, 0x7b),
            green: Color::Rgb(0x98, 0xc3, 0x79),
            blue: Color::Rgb(0x61, 0xaf, 0xef),
            violet: Color::Rgb(0xc6, 0x78, 0xdd),
            cyan: Color::Rgb(0x56, 0xb6, 0xc2),
        }
    }
}

/// The published One Light values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the One Light set from
/// atom/one-light-syntax, independent of the crate that supplies the values. Its
/// hues are darker than the dark column's so they stay readable on the light
/// base.
///
/// Two fields are documented additions to the set's role names: the gray tone
/// (`mono-3`) and the dark orange tone (`hue-6`). The set labels two of its
/// tones "orange": the `yellow` field takes the lighter one (`hue-6-2`) and the
/// `orange` field the darker one. The `selection` field is the published
/// `syntax-selection-color`: the base darkened by eight percent. No slot sits on
/// the set's second red, so the fixture carries no field for it.
pub(crate) struct OneLightPalette {
    pub bg: Color,
    pub fg: Color,
    pub selection: Color,
    pub gray: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub green: Color,
    pub blue: Color,
    pub violet: Color,
    pub cyan: Color,
}

impl OneLightPalette {
    pub const fn one_light() -> Self {
        Self {
            bg: Color::Rgb(0xfa, 0xfa, 0xfa),
            fg: Color::Rgb(0x38, 0x3a, 0x42),
            selection: Color::Rgb(0xe5, 0xe5, 0xe6),
            gray: Color::Rgb(0xa0, 0xa1, 0xa7),
            red: Color::Rgb(0xe4, 0x56, 0x49),
            orange: Color::Rgb(0x98, 0x68, 0x01),
            yellow: Color::Rgb(0xc1, 0x84, 0x01),
            green: Color::Rgb(0x50, 0xa1, 0x4f),
            blue: Color::Rgb(0x40, 0x78, 0xf2),
            violet: Color::Rgb(0xa6, 0x26, 0xa4),
            cyan: Color::Rgb(0x01, 0x84, 0xbc),
        }
    }
}

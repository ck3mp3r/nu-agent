use ratatui::style::Color;

/// The official Dracula values, pinned here as the golden expectation.
///
/// The fixture is the test's own copy of the Dracula specification from
/// draculatheme.com, independent of the crate that supplies the values. Dracula
/// is one dark palette, not a column per mode: eleven tones, each carrying a
/// role. Every tone is a field: no Dracula tone sits off a palette slot.
pub(crate) struct DraculaPalette {
    pub bg: Color,
    pub fg: Color,
    pub selection: Color,
    pub comment: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub green: Color,
    pub purple: Color,
    pub cyan: Color,
    pub pink: Color,
}

impl DraculaPalette {
    pub const fn dracula() -> Self {
        Self {
            bg: Color::Rgb(0x28, 0x2a, 0x36),
            fg: Color::Rgb(0xf8, 0xf8, 0xf2),
            selection: Color::Rgb(0x44, 0x47, 0x5a),
            comment: Color::Rgb(0x62, 0x72, 0xa4),
            red: Color::Rgb(0xff, 0x55, 0x55),
            orange: Color::Rgb(0xff, 0xb8, 0x6c),
            yellow: Color::Rgb(0xf1, 0xfa, 0x8c),
            green: Color::Rgb(0x50, 0xfa, 0x7b),
            purple: Color::Rgb(0xbd, 0x93, 0xf9),
            cyan: Color::Rgb(0x8b, 0xe9, 0xfd),
            pink: Color::Rgb(0xff, 0x79, 0xc6),
        }
    }
}

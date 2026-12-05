use super::theme_support_test::{
    CatppuccinPalette, DraculaPalette, GruvboxPalette, NordPalette, OneDarkPalette,
    OneLightPalette, Result, SolarizedPalette, TokyoNightPalette, canonical,
};
use agnt_render::ThemeName;

/// WHEN a theme name resolves, THE canonical palette SHALL be the palette of
/// that family, and no two names SHALL resolve alike.
#[test]
fn theme_name_resolves_to_its_family_palette() {
    let cases = [
        (ThemeName::CatppuccinMocha, CatppuccinPalette::mocha()),
        (ThemeName::CatppuccinLatte, CatppuccinPalette::latte()),
        (ThemeName::CatppuccinFrappe, CatppuccinPalette::frappe()),
        (
            ThemeName::CatppuccinMacchiato,
            CatppuccinPalette::macchiato(),
        ),
    ];

    let mut resolved = Vec::new();
    for (name, expected) in cases {
        let palette = name.resolve();
        assert_eq!(palette.bg, canonical(expected.base), "{name:?} base");
        assert_eq!(palette.fg, canonical(expected.text), "{name:?} text");
        assert_eq!(palette.tool, canonical(expected.mauve), "{name:?} tool");
        resolved.push(palette);
    }

    let nord_expected = NordPalette::nord();
    let nord = ThemeName::Nord.resolve();
    assert_eq!(nord.bg, canonical(nord_expected.nord0), "Nord base");
    assert_eq!(nord.fg, canonical(nord_expected.nord6), "Nord text");
    assert_eq!(nord.tool, canonical(nord_expected.nord10), "Nord tool");
    resolved.push(nord);

    let gruvbox_dark_expected = GruvboxPalette::gruvbox_dark();
    let gruvbox_dark = ThemeName::GruvboxDark.resolve();
    assert_eq!(
        gruvbox_dark.bg,
        canonical(gruvbox_dark_expected.dark0),
        "GruvboxDark base"
    );
    assert_eq!(
        gruvbox_dark.fg,
        canonical(gruvbox_dark_expected.light1),
        "GruvboxDark text"
    );
    assert_eq!(
        gruvbox_dark.tool,
        canonical(gruvbox_dark_expected.violet),
        "GruvboxDark tool"
    );
    resolved.push(gruvbox_dark);

    let gruvbox_light_expected = GruvboxPalette::gruvbox_light();
    let gruvbox_light = ThemeName::GruvboxLight.resolve();
    assert_eq!(
        gruvbox_light.bg,
        canonical(gruvbox_light_expected.light0),
        "GruvboxLight base"
    );
    assert_eq!(
        gruvbox_light.fg,
        canonical(gruvbox_light_expected.dark1),
        "GruvboxLight text"
    );
    assert_eq!(
        gruvbox_light.tool,
        canonical(gruvbox_light_expected.violet),
        "GruvboxLight tool"
    );
    resolved.push(gruvbox_light);

    let solarized_dark_expected = SolarizedPalette::solarized_dark();
    let solarized_dark = ThemeName::SolarizedDark.resolve();
    assert_eq!(
        solarized_dark.bg,
        canonical(solarized_dark_expected.base03),
        "SolarizedDark base"
    );
    assert_eq!(
        solarized_dark.fg,
        canonical(solarized_dark_expected.base0),
        "SolarizedDark text"
    );
    assert_eq!(
        solarized_dark.tool,
        canonical(solarized_dark_expected.magenta),
        "SolarizedDark tool"
    );
    resolved.push(solarized_dark);

    let solarized_light_expected = SolarizedPalette::solarized_light();
    let solarized_light = ThemeName::SolarizedLight.resolve();
    assert_eq!(
        solarized_light.bg,
        canonical(solarized_light_expected.base3),
        "SolarizedLight base"
    );
    assert_eq!(
        solarized_light.fg,
        canonical(solarized_light_expected.base00),
        "SolarizedLight text"
    );
    assert_eq!(
        solarized_light.tool,
        canonical(solarized_light_expected.magenta),
        "SolarizedLight tool"
    );
    resolved.push(solarized_light);

    let tokyo_night_expected = TokyoNightPalette::tokyo_night();
    let tokyo_night = ThemeName::TokyoNight.resolve();
    assert_eq!(
        tokyo_night.bg,
        canonical(tokyo_night_expected.bg),
        "TokyoNight base"
    );
    assert_eq!(
        tokyo_night.fg,
        canonical(tokyo_night_expected.fg),
        "TokyoNight text"
    );
    assert_eq!(
        tokyo_night.tool,
        canonical(tokyo_night_expected.purple),
        "TokyoNight tool"
    );
    resolved.push(tokyo_night);

    let tokyo_night_storm_expected = TokyoNightPalette::tokyo_night_storm();
    let tokyo_night_storm = ThemeName::TokyoNightStorm.resolve();
    assert_eq!(
        tokyo_night_storm.bg,
        canonical(tokyo_night_storm_expected.bg),
        "TokyoNightStorm base"
    );
    assert_eq!(
        tokyo_night_storm.fg,
        canonical(tokyo_night_storm_expected.fg),
        "TokyoNightStorm text"
    );
    assert_eq!(
        tokyo_night_storm.tool,
        canonical(tokyo_night_storm_expected.purple),
        "TokyoNightStorm tool"
    );
    resolved.push(tokyo_night_storm);

    let tokyo_night_day_expected = TokyoNightPalette::tokyo_night_day();
    let tokyo_night_day = ThemeName::TokyoNightDay.resolve();
    assert_eq!(
        tokyo_night_day.bg,
        canonical(tokyo_night_day_expected.bg),
        "TokyoNightDay base"
    );
    assert_eq!(
        tokyo_night_day.fg,
        canonical(tokyo_night_day_expected.fg),
        "TokyoNightDay text"
    );
    assert_eq!(
        tokyo_night_day.tool,
        canonical(tokyo_night_day_expected.purple),
        "TokyoNightDay tool"
    );
    resolved.push(tokyo_night_day);

    let dracula_expected = DraculaPalette::dracula();
    let dracula = ThemeName::Dracula.resolve();
    assert_eq!(dracula.bg, canonical(dracula_expected.bg), "Dracula base");
    assert_eq!(dracula.fg, canonical(dracula_expected.fg), "Dracula text");
    assert_eq!(
        dracula.tool,
        canonical(dracula_expected.purple),
        "Dracula tool"
    );
    resolved.push(dracula);

    let one_dark_expected = OneDarkPalette::one_dark();
    let one_dark = ThemeName::OneDark.resolve();
    assert_eq!(one_dark.bg, canonical(one_dark_expected.bg), "OneDark base");
    assert_eq!(one_dark.fg, canonical(one_dark_expected.fg), "OneDark text");
    assert_eq!(
        one_dark.tool,
        canonical(one_dark_expected.violet),
        "OneDark tool"
    );
    resolved.push(one_dark);

    let one_light_expected = OneLightPalette::one_light();
    let one_light = ThemeName::OneLight.resolve();
    assert_eq!(
        one_light.bg,
        canonical(one_light_expected.bg),
        "OneLight base"
    );
    assert_eq!(
        one_light.fg,
        canonical(one_light_expected.fg),
        "OneLight text"
    );
    assert_eq!(
        one_light.tool,
        canonical(one_light_expected.violet),
        "OneLight tool"
    );
    resolved.push(one_light);

    for (index, left) in resolved.iter().enumerate() {
        for right in &resolved[index + 1..] {
            assert_ne!(left, right, "two theme names must not resolve alike");
        }
    }
}

#[test]
fn theme_name_all_returns_every_family() {
    assert_eq!(
        ThemeName::all(),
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
    );
}

#[test]
fn theme_name_from_name_accepts_new_flavors() {
    assert_eq!(
        ThemeName::from_name("catppuccin-frappe"),
        Some(ThemeName::CatppuccinFrappe)
    );
    assert_eq!(
        ThemeName::from_name("catppuccin-macchiato"),
        Some(ThemeName::CatppuccinMacchiato)
    );
    assert_eq!(ThemeName::from_name("Nord"), Some(ThemeName::Nord));
    assert_eq!(ThemeName::from_name("nord"), Some(ThemeName::Nord));
    assert_eq!(
        ThemeName::from_name("GruvboxDark"),
        Some(ThemeName::GruvboxDark)
    );
    assert_eq!(
        ThemeName::from_name("gruvbox-dark"),
        Some(ThemeName::GruvboxDark)
    );
    assert_eq!(
        ThemeName::from_name("GruvboxLight"),
        Some(ThemeName::GruvboxLight)
    );
    assert_eq!(
        ThemeName::from_name("gruvbox-light"),
        Some(ThemeName::GruvboxLight)
    );
    assert_eq!(
        ThemeName::from_name("SolarizedDark"),
        Some(ThemeName::SolarizedDark)
    );
    assert_eq!(
        ThemeName::from_name("solarized-dark"),
        Some(ThemeName::SolarizedDark)
    );
    assert_eq!(
        ThemeName::from_name("SolarizedLight"),
        Some(ThemeName::SolarizedLight)
    );
    assert_eq!(
        ThemeName::from_name("solarized-light"),
        Some(ThemeName::SolarizedLight)
    );
    assert_eq!(
        ThemeName::from_name("TokyoNight"),
        Some(ThemeName::TokyoNight)
    );
    assert_eq!(
        ThemeName::from_name("tokyo-night"),
        Some(ThemeName::TokyoNight)
    );
    assert_eq!(
        ThemeName::from_name("TokyoNightStorm"),
        Some(ThemeName::TokyoNightStorm)
    );
    assert_eq!(
        ThemeName::from_name("tokyo-night-storm"),
        Some(ThemeName::TokyoNightStorm)
    );
    assert_eq!(
        ThemeName::from_name("TokyoNightDay"),
        Some(ThemeName::TokyoNightDay)
    );
    assert_eq!(
        ThemeName::from_name("tokyo-night-day"),
        Some(ThemeName::TokyoNightDay)
    );
    assert_eq!(ThemeName::from_name("Dracula"), Some(ThemeName::Dracula));
    assert_eq!(ThemeName::from_name("dracula"), Some(ThemeName::Dracula));
    assert_eq!(ThemeName::from_name("OneDark"), Some(ThemeName::OneDark));
    assert_eq!(ThemeName::from_name("one-dark"), Some(ThemeName::OneDark));
    assert_eq!(ThemeName::from_name("OneLight"), Some(ThemeName::OneLight));
    assert_eq!(ThemeName::from_name("one-light"), Some(ThemeName::OneLight));
}

#[test]
fn theme_name_kebab_name_returns_canonical_kebab_case() {
    assert_eq!(ThemeName::CatppuccinMocha.kebab_name(), "catppuccin-mocha");
    assert_eq!(ThemeName::CatppuccinLatte.kebab_name(), "catppuccin-latte");
    assert_eq!(
        ThemeName::CatppuccinFrappe.kebab_name(),
        "catppuccin-frappe"
    );
    assert_eq!(
        ThemeName::CatppuccinMacchiato.kebab_name(),
        "catppuccin-macchiato"
    );
    assert_eq!(ThemeName::Nord.kebab_name(), "nord");
    assert_eq!(ThemeName::GruvboxDark.kebab_name(), "gruvbox-dark");
    assert_eq!(ThemeName::GruvboxLight.kebab_name(), "gruvbox-light");
    assert_eq!(ThemeName::SolarizedDark.kebab_name(), "solarized-dark");
    assert_eq!(ThemeName::SolarizedLight.kebab_name(), "solarized-light");
    assert_eq!(ThemeName::TokyoNight.kebab_name(), "tokyo-night");
    assert_eq!(ThemeName::TokyoNightStorm.kebab_name(), "tokyo-night-storm");
    assert_eq!(ThemeName::TokyoNightDay.kebab_name(), "tokyo-night-day");
    assert_eq!(ThemeName::Dracula.kebab_name(), "dracula");
    assert_eq!(ThemeName::OneDark.kebab_name(), "one-dark");
    assert_eq!(ThemeName::OneLight.kebab_name(), "one-light");
}

#[test]
fn theme_name_kebab_name_round_trips_through_from_name() {
    for name in ThemeName::all() {
        let kebab = name.kebab_name();
        assert_eq!(
            ThemeName::from_name(kebab),
            Some(name),
            "kebab name {kebab} must resolve back to {name:?}"
        );
    }
}

#[test]
fn theme_pref_kebab_value_resolves_after_round_trip() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let path = dir.path().join("theme.json");
    let pref = agnt_runtime::theme_pref::ThemePreference {
        theme: Some("catppuccin-frappe".to_string()),
    };

    // -- Exec
    pref.save_to(&path)?;
    let loaded = agnt_runtime::theme_pref::ThemePreference::load_from(&path)?;
    let name = loaded
        .theme
        .as_deref()
        .ok_or("theme should be present after round-trip")?;

    // -- Check: the persisted kebab name still resolves to a ThemeName.
    assert_eq!(
        ThemeName::from_name(name),
        Some(ThemeName::CatppuccinFrappe)
    );
    Ok(())
}

pub use agnt_render::transcript::highlight;
pub mod chrome;
pub mod layout;
pub mod modal;
pub mod theme;

#[cfg(test)]
#[path = "../../test/rendering/chrome.rs"]
mod chrome_test;

#[cfg(test)]
#[path = "../../test/rendering/layout.rs"]
mod layout_test;

#[cfg(test)]
#[path = "../../test/rendering/modal.rs"]
mod modal_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/support.rs"]
mod theme_support_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/palette.rs"]
mod theme_palette_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/catppuccin.rs"]
mod theme_golden_catppuccin_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/nord.rs"]
mod theme_golden_nord_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/gruvbox.rs"]
mod theme_golden_gruvbox_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/solarized.rs"]
mod theme_golden_solarized_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/tokyonight.rs"]
mod theme_golden_tokyonight_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/dracula.rs"]
mod theme_golden_dracula_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/golden/one_dark.rs"]
mod theme_golden_one_dark_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/theme_name.rs"]
mod theme_name_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/diff.rs"]
mod theme_diff_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/record.rs"]
mod theme_record_test;

#[cfg(test)]
#[path = "../../test/rendering/theme/markdown.rs"]
mod theme_markdown_test;

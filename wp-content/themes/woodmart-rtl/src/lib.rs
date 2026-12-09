#![forbid(unsafe_code)]
//! WoodMart RTL — classic WPRS theme port of WoodMart (Iran WoodMart 8.5.x).
//!
//! Scope: classic templates + 664 XTS option defaults + WHB header + wprs-woo
//! shop routes + WoodMart RTL stylesheet. Elementor / full XTS admin UI are
//! out of band for the classic Theme trait — see `CONVERSION_STATUS.md`.

pub mod admin_ui;
mod blog;
mod colors;
mod footer;
mod header;
mod hooks;
mod options;
mod page_title;
mod searchform;
mod shop;
mod sidebar;
mod templates;
mod toolbar;

pub use colors::{ColorSettings, OPTION_COLORS, css_variables, load_colors, save_colors};
pub use header::{HeaderNode, default_header, load_header, render_header};
pub use hooks::{BACKLOG_HOOKS, REGISTERED_HOOKS, backlog_count, registered_count};
pub use options::{ThemeOptions, OPTION_THEME, load_options, options_count, save_options};

use wprs_theme::classic::{Templates, Theme};
use wprs_theme::{ThemeContext, ThemeError};

pub const SLUG: &str = "woodmart-rtl";
pub const NAME: &str = "WoodMart RTL";
pub const VERSION: &str = "0.5.0";

pub struct WoodmartRtl;

/// Theme instance registered in `crates/wprs/src/main.rs` (`CLASSIC_THEMES`).
pub static THEME: WoodmartRtl = WoodmartRtl;

impl<C: ThemeContext + 'static> Theme<C> for WoodmartRtl {
    fn stylesheet(&self) -> &'static str {
        SLUG
    }

    fn style_css(&self) -> &'static str {
        include_str!("../style.css")
    }

    fn templates(&self, templates: &mut Templates<C>) {
        templates::register(templates);
    }

    fn files(&self) -> &'static [&'static str] {
        &[
            "header.php",
            "footer.php",
            "index.php",
            "single.php",
            "page.php",
            "404.php",
            "search.php",
            "archive.php",
        ]
    }

    fn setup(&self, ctx: &mut C) -> Result<(), ThemeError> {
        templates::setup_theme(ctx)
    }

    fn file_contents(&self, path: &str) -> Option<&'static str> {
        match path {
            "assets/css/theme-rtl.css" => Some(include_str!("../assets/css/theme-rtl.css")),
            "assets/js/theme.js" => Some(include_str!("../assets/js/theme.js")),
            "data/woodmart-options-defaults.json" => {
                Some(include_str!("../data/woodmart-options-defaults.json"))
            }
            "data/header-settings.json" => Some(include_str!("../data/header-settings.json")),
            _ => None,
        }
    }
}

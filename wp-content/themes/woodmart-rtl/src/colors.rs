//! WoodMart colors + typography → CSS variables (from options catalog).

use crate::options::{ThemeOptions, load_options, save_options};
use wprs_options::{OptionsContext, OptionsWriteContext};

pub use crate::options::OPTION_THEME as OPTION_COLORS;

#[derive(Debug, Clone, Default)]
pub struct ColorSettings;

pub fn load_colors<C: OptionsContext>(ctx: &mut C) -> ThemeOptions {
    load_options(ctx)
}

pub fn save_colors<C: OptionsWriteContext>(
    ctx: &mut C,
    colors: &ThemeOptions,
) -> Result<(), String> {
    save_options(ctx, colors)
}

pub fn css_variables_from_ctx<C: OptionsContext>(ctx: &mut C) -> String {
    css_variables(&load_options(ctx))
}

pub fn css_variables(opts: &ThemeOptions) -> String {
    let primary = opts.color("primary-color", "#83b735");
    let secondary = opts.color("secondary-color", "#fbbc34");
    let mut link = opts.color("link-color", "");
    if link.is_empty() {
        link = opts.typography_field("text-font", "color", "#333333");
    }
    let link_hover = opts.color("link-hover-color", "#242424");
    let text = opts.typography_field("text-font", "color", "#767676");
    let text_size = opts.typography_field("text-font", "font-size", "14");
    let text_weight = opts.typography_field("text-font", "font-weight", "400");
    let text_family = opts.typography_family("text-font", "Shabnam");
    let title_family = opts.typography_family("primary-font", "Shabnam");
    let title_weight = opts.typography_field("primary-font", "font-weight", "600");
    let title_color = opts.typography_field("primary-font", "color", "#242424");
    let title_transform = opts.typography_field("primary-font", "text-transform", "none");
    let entities_family = opts.typography_family("post-titles-font", &title_family);
    let entities_weight = opts.typography_field("post-titles-font", "font-weight", "600");
    let entities_color = opts.typography_field("post-titles-font", "color", "#333333");
    let widget_family = opts.typography_family("widget-titles-font", &title_family);
    let widget_weight = opts.typography_field("widget-titles-font", "font-weight", "600");
    let btn_default_bg = opts.color("btns_default_bg", &primary);
    let btn_default_bg_hover = opts.color("btns_default_bg_hover", "#6f9c2c");
    let btn_shop_bg = opts.color("btns_shop_bg", &secondary);
    let btn_shop_bg_hover = opts.color("btns_shop_bg_hover", "#e0a82a");
    let success_bg = opts.color("success_notice_bg", "#459647");
    let warning_bg = opts.color("warning_notice_bg", "#E0B252");
    let container = match opts.str("site_width").as_str() {
        "full-width" => "100%".into(),
        "custom" => format!("{}px", opts.i64("site_custom_width", 1222)),
        _ => "1222px".into(),
    };
    let dark = opts.bool("dark_version");
    let bg = if dark { "#1a1a1a" } else { "#ffffff" };
    let radius = {
        let r = opts.str("rounding_size");
        if r.is_empty() {
            "6px".into()
        } else if r.chars().all(|c| c.is_ascii_digit()) {
            format!("{r}px")
        } else {
            r
        }
    };
    let custom_css = opts.str("custom_css");

    format!(
        r#":root {{
  --wd-primary-color: {primary};
  --wd-alternative-color: {secondary};
  --wd-link-color: {link};
  --wd-link-color-hover: {link_hover};
  --wd-text-color: {text};
  --wd-text-font: {text_family}, Tahoma, sans-serif;
  --wd-text-font-size: {text_size}px;
  --wd-text-font-weight: {text_weight};
  --wd-title-font: {title_family}, Tahoma, sans-serif;
  --wd-title-font-weight: {title_weight};
  --wd-title-color: {title_color};
  --wd-title-transform: {title_transform};
  --wd-entities-title-font: {entities_family}, Tahoma, sans-serif;
  --wd-entities-title-font-weight: {entities_weight};
  --wd-entities-title-color: {entities_color};
  --wd-widget-title-font: {widget_family}, Tahoma, sans-serif;
  --wd-widget-title-font-weight: {widget_weight};
  --btn-default-bgcolor: {btn_default_bg};
  --btn-default-bgcolor-hover: {btn_default_bg_hover};
  --btn-accented-bgcolor: {btn_shop_bg};
  --btn-accented-bgcolor-hover: {btn_shop_bg_hover};
  --notices-success-bg: {success_bg};
  --notices-warning-bg: {warning_bg};
  --wd-bg: {bg};
  --wd-font: var(--wd-text-font);
  --wd-container: {container};
  --wd-brd-radius: {radius};
}}
{custom_css}
"#
    )
}

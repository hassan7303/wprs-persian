//! WoodMart Header Builder — WHB element types + header classes from PHP.

use crate::options::{OPTION_HEADER, ThemeOptions, load_options};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use wprs_options::OptionsContext;
use wprs_plugin_woo::storage::load_cart;
use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct HeaderNode {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub content: Vec<HeaderNode>,
    #[serde(default)]
    pub params: JsonValue,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct HeaderSettings {
    #[serde(default)]
    pub overlap: bool,
    #[serde(default)]
    pub boxed: bool,
    #[serde(default)]
    pub full_width: bool,
    #[serde(default)]
    pub sticky_shadow: bool,
    #[serde(default)]
    pub sticky_effect: String,
    #[serde(default)]
    pub sticky_clone: bool,
    #[serde(default)]
    pub hide_on_scroll: bool,
    #[serde(default)]
    pub id: String,
}

pub fn default_header() -> HeaderNode {
    serde_json::from_str(include_str!("../data/default-header.json"))
        .expect("default-header.json")
}

pub fn default_header_settings() -> HeaderSettings {
    serde_json::from_str(include_str!("../data/header-settings.json"))
        .unwrap_or_default()
}

pub fn load_header<C: OptionsContext>(ctx: &mut C) -> HeaderNode {
    if let Ok(wprs_php::Value::String(bytes)) = wprs_options::get(ctx, OPTION_HEADER, None) {
        if let Ok(node) = serde_json::from_slice::<HeaderNode>(&bytes) {
            return node;
        }
    }
    default_header()
}

pub fn load_header_settings<C: OptionsContext>(ctx: &mut C) -> HeaderSettings {
    if let Ok(wprs_php::Value::String(bytes)) =
        wprs_options::get(ctx, "woodmart_rtl_header_settings", None)
    {
        if let Ok(s) = serde_json::from_slice::<HeaderSettings>(&bytes) {
            return s;
        }
    }
    default_header_settings()
}

/// PHP `woodmart_get_header_classes()`.
fn header_classes(settings: &HeaderSettings) -> String {
    let id = if settings.id.is_empty() {
        "default"
    } else {
        settings.id.as_str()
    };
    let mut class = format!("whb-header whb-{id} woodmart-header");
    if settings.overlap {
        class.push_str(" whb-overcontent");
    }
    if settings.overlap && settings.boxed {
        class.push_str(" whb-boxed");
    }
    if settings.full_width {
        class.push_str(" whb-full-width");
    }
    if settings.sticky_shadow {
        class.push_str(" whb-sticky-shadow");
    }
    let effect = if settings.sticky_effect.is_empty() {
        "stick"
    } else {
        settings.sticky_effect.as_str()
    };
    class.push_str(&format!(" whb-scroll-{effect}"));
    if settings.sticky_clone && effect == "slide" {
        class.push_str(" whb-sticky-clone");
    } else {
        class.push_str(" whb-sticky-real");
    }
    if settings.hide_on_scroll {
        class.push_str(" whb-hide-on-scroll");
    }
    class
}

fn param_str(params: &JsonValue, key: &str) -> String {
    params
        .get(key)
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.get("value").and_then(|x| x.as_str()).map(|s| s.to_string()))
        })
        .unwrap_or_default()
}

pub fn render_header_from_ctx<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    let root = load_header(ctx);
    render_header(ctx, &root, &opts)
}

pub fn render_header<C: ThemeContext>(
    ctx: &mut C,
    root: &HeaderNode,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    let settings = load_header_settings(ctx);
    let classes = header_classes(&settings);
    echo(ctx, &format!(r#"<header class="{classes}" dir="rtl">"#));
    for row in &root.content {
        render_node(ctx, row, opts)?;
    }
    echo(ctx, "</header>\n");
    Ok(())
}

fn render_node<C: ThemeContext>(
    ctx: &mut C,
    node: &HeaderNode,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    match node.node_type.as_str() {
        "root" => {
            for child in &node.content {
                render_node(ctx, child, opts)?;
            }
        }
        "row" => {
            let class = if node.class.is_empty() {
                format!("whb-row whb-{}", node.id)
            } else {
                format!("whb-row {}", node.class)
            };
            echo(ctx, &format!(r#"<div class="{class}" id="{}">"#, node.id));
            echo(ctx, r#"<div class="container whb-flex-row">"#);
            for child in &node.content {
                render_node(ctx, child, opts)?;
            }
            echo(ctx, "</div></div>");
        }
        "column" => {
            let class = if node.class.is_empty() {
                "whb-column".into()
            } else {
                format!("whb-column {}", node.class)
            };
            echo(ctx, &format!(r#"<div class="{class}">"#));
            for child in &node.content {
                render_node(ctx, child, opts)?;
            }
            echo(ctx, "</div>");
        }
        "logo" => {
            let title = param_str(&node.params, "title");
            let title = if title.is_empty() {
                "وودمارت RTL".into()
            } else {
                title
            };
            let url = param_str(&node.params, "url");
            let href = if url.is_empty() { "/" } else { url.as_str() };
            echo(
                ctx,
                &format!(
                    r#"<div class="site-logo"><a class="wd-logo wd-header-logo" href="{href}" rel="home">{title}</a></div>"#
                ),
            );
        }
        "main-menu" | "menu" => {
            echo(
                ctx,
                r#"<nav class="wd-header-nav wd-nav-wrapper wd-header-main-nav" aria-label="منوی اصلی"><ul class="menu wd-nav wd-nav-main wd-style-default wd-underline">
<li class="menu-item menu-item-type-custom"><a href="/">خانه</a></li>
<li class="menu-item"><a href="/shop">فروشگاه</a></li>
<li class="menu-item"><a href="/cart">سبد خرید</a></li>
<li class="menu-item"><a href="/checkout">تسویه حساب</a></li>
<li class="menu-item"><a href="/my-account">حساب کاربری</a></li>
</ul></nav>"#,
            );
        }
        "categories" => {
            echo(
                ctx,
                r#"<div class="wd-header-nav wd-header-cats wd-header-cats-event-hover">
<a href="/shop" class="menu-opener wd-tools-element"><span class="menu-opener-icon"></span><span class="menu-opener-label">دسته‌بندی‌ها</span></a>
<div class="wd-dropdown wd-dropdown-cats">
<ul class="wd-nav wd-nav-vertical">
<li class="menu-item"><a href="/shop">همه محصولات</a></li>
</ul></div></div>"#,
            );
        }
        "search" | "mobile-search" => {
            let placeholder = param_str(&node.params, "placeholder");
            let ph = if placeholder.is_empty() {
                "جستجو محصولات…"
            } else {
                placeholder.as_str()
            };
            let form_class = if node.node_type == "mobile-search" {
                "wd-search-form searchform wd-header-search-mobile"
            } else {
                "wd-search-form searchform wd-header-search"
            };
            echo(
                ctx,
                &format!(
                    r#"<div class="wd-header-search wd-tools-element">
<form class="{form_class}" action="/" method="get" role="search">
<input type="search" class="search-field" name="s" placeholder="{ph}" />
<input type="hidden" name="post_type" value="product" />
<button type="submit" class="button searchsubmit">جستجو</button>
</form></div>"#
                ),
            );
        }
        "cart" => {
            let count = cart_count(ctx);
            echo(
                ctx,
                &format!(
                    r#"<div class="wd-header-cart wd-tools-element wd-design-1">
<a href="/cart" title="سبد خرید" class="wd-tools-link">
<span class="wd-tools-icon"></span>
<span class="wd-tools-text">سبد</span>
<span class="wd-cart-number wd-tools-count"><span class="wd-cart-number_inner">{count}</span></span>
</a></div>"#
                ),
            );
        }
        "wishlist" => {
            echo(
                ctx,
                r#"<div class="wd-header-wishlist wd-tools-element">
<a href="/wishlist" title="علاقه‌مندی‌ها" class="wd-tools-link"><span class="wd-tools-icon"></span><span class="wd-tools-text">علاقه‌مندی</span></a>
</div>"#,
            );
        }
        "compare" => {
            echo(
                ctx,
                r#"<div class="wd-header-compare wd-tools-element">
<a href="/compare" title="مقایسه" class="wd-tools-link"><span class="wd-tools-icon"></span><span class="wd-tools-text">مقایسه</span></a>
</div>"#,
            );
        }
        "account" => {
            echo(
                ctx,
                r#"<div class="wd-header-my-account wd-tools-element wd-event-hover">
<a href="/my-account" title="حساب کاربری" class="wd-tools-link"><span class="wd-tools-icon"></span><span class="wd-tools-text">حساب کاربری</span></a>
</div>"#,
            );
        }
        "burger" => {
            echo(
                ctx,
                r##"<div class="wd-header-mobile-nav wd-tools-element wd-header-burger">
<a href="#" class="wd-nav-burger wd-tools-link" role="button" aria-label="منوی موبایل" aria-expanded="false">
<span class="wd-tools-icon"></span>
</a></div>"##,
            );
        }
        "text" | "html-block" => {
            let content = param_str(&node.params, "content");
            if content.is_empty() {
                echo(ctx, r#"<div class="whb-text-element"></div>"#);
            } else {
                echo(
                    ctx,
                    &format!(r#"<div class="whb-text-element wd-html-block">{content}</div>"#),
                );
            }
        }
        "info-box" => {
            let title = param_str(&node.params, "title");
            let subtitle = param_str(&node.params, "subtitle");
            echo(
                ctx,
                &format!(
                    r#"<div class="wd-info-box whb-info-box"><div class="info-box-content"><div class="info-box-title">{title}</div><div class="info-box-subtitle">{subtitle}</div></div></div>"#
                ),
            );
        }
        "button" => {
            let text = param_str(&node.params, "text");
            let link = param_str(&node.params, "link");
            let text = if text.is_empty() { "دکمه" } else { text.as_str() };
            let href = if link.is_empty() { "#" } else { link.as_str() };
            echo(
                ctx,
                &format!(r#"<a class="btn btn-color-primary btn-style-default btn-size-small" href="{href}">{text}</a>"#),
            );
        }
        "social" => {
            let mut out = String::from(r#"<div class="wd-social-icons wd-style-default wd-header-social">"#);
            for (key, label, path) in [
                ("fb_link", "فیسبوک", "facebook"),
                ("twitter", "توییتر", "twitter"),
                ("instagram", "اینستاگرام", "instagram"),
                ("youtube", "یوتیوب", "youtube"),
                ("telegram", "تلگرام", "telegram"),
                ("whatsapp", "واتساپ", "whatsapp"),
            ] {
                let url = opts.str(key);
                if !url.is_empty() {
                    out.push_str(&format!(
                        r#"<a href="{url}" class="wd-{path} wd-social-icon" title="{label}" target="_blank" rel="noopener"></a>"#
                    ));
                }
            }
            out.push_str("</div>");
            echo(ctx, &out);
        }
        "languages" => {
            echo(
                ctx,
                r#"<div class="wd-header-languages wd-tools-element"><span class="wd-tools-text">FA</span></div>"#,
            );
        }
        "space" | "divider" => {
            let width = param_str(&node.params, "width");
            let style_attr = if width.is_empty() {
                String::new()
            } else {
                format!(" style=\"width:{width}px\"")
            };
            echo(
                ctx,
                &format!(
                    r#"<div class="whb-{ty}"{style_attr}></div>"#,
                    ty = node.node_type,
                    style_attr = style_attr
                ),
            );
        }
        "sticky-navigation" => {
            echo(
                ctx,
                r#"<div class="wd-sticky-nav"><a href="/shop" class="wd-nav-opener">منوی چسبان</a></div>"#,
            );
        }
        other => {
            echo(
                ctx,
                &format!(r#"<!-- unsupported header element: {other} -->"#),
            );
        }
    }
    Ok(())
}

fn cart_count<C: ThemeContext>(ctx: &mut C) -> u32 {
    load_cart(ctx, "guest").count()
}

//! Mobile sticky navbar (WoodMart `sticky_toolbar` options).

use crate::options::ThemeOptions;
use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

pub fn render_sticky_toolbar<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    let enabled = match opts.get("sticky_toolbar") {
        None => true, // WoodMart default
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
        Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        _ => true,
    };
    if !enabled {
        return Ok(());
    }

    let show_labels = match opts.get("sticky_toolbar_label") {
        None => true,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
        _ => true,
    };

    let fields = match opts.get("sticky_toolbar_fields") {
        Some(serde_json::Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect::<Vec<_>>(),
        _ => vec![
            "shop".into(),
            "sidebar".into(),
            "wishlist".into(),
            "cart".into(),
            "account".into(),
        ],
    };

    echo(
        ctx,
        r#"<div class="wd-toolbar" dir="rtl" role="navigation" aria-label="نوار موبایل">"#,
    );
    for field in &fields {
        let (href, label) = toolbar_item(opts, field);
        echo(
            ctx,
            &format!(
                r#"<div class="wd-toolbar-item wd-toolbar-{field}"><a href="{href}">"#
            ),
        );
        echo(ctx, r#"<span class="wd-toolbar-icon"></span>"#);
        if show_labels {
            echo(
                ctx,
                &format!(r#"<span class="wd-toolbar-label">{label}</span>"#),
            );
        }
        echo(ctx, "</a></div>");
    }
    echo(ctx, "</div>\n");
    Ok(())
}

fn toolbar_item(opts: &ThemeOptions, field: &str) -> (String, String) {
    match field {
        "shop" | "shop_page" => ("/shop".into(), "فروشگاه".into()),
        "cart" => ("/cart".into(), "سبد".into()),
        "account" | "my-account" => ("/my-account".into(), "حساب".into()),
        "wishlist" => ("/wishlist".into(), "علاقه‌مندی".into()),
        "compare" => ("/compare".into(), "مقایسه".into()),
        "home" => ("/".into(), "خانه".into()),
        "sidebar" => ("#wd-sidebar".into(), "فیلتر".into()),
        "link_1" => (
            nonempty(opts.str("link_1_url"), "/"),
            nonempty(opts.str("link_1_text"), "لینک ۱"),
        ),
        "link_2" => (
            nonempty(opts.str("link_2_url"), "/"),
            nonempty(opts.str("link_2_text"), "لینک ۲"),
        ),
        "link_3" => (
            nonempty(opts.str("link_3_url"), "/"),
            nonempty(opts.str("link_3_text"), "لینک ۳"),
        ),
        "link_4" => (
            nonempty(opts.str("link_4_url"), "/"),
            nonempty(opts.str("link_4_text"), "لینک ۴"),
        ),
        "link_5" => (
            nonempty(opts.str("link_5_url"), "/"),
            nonempty(opts.str("link_5_text"), "لینک ۵"),
        ),
        other => ("#".into(), other.into()),
    }
}

fn nonempty(s: String, fallback: &str) -> String {
    if s.is_empty() {
        fallback.into()
    } else {
        s
    }
}

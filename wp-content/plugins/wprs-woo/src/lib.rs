#![forbid(unsafe_code)]
//! **WPRS Woo** — minimal WooCommerce-compatible commerce layer for WPRS.
//!
//! Provides catalog/cart/checkout models, admin UI, JSON API via
//! `admin.php?page=wprs-woo-api`, and shortcodes for classic themes.
//!
//! Note: full `/wc/v3` REST route registration is not exposed by `wprs-sdk`
//! today; the JSON admin API + in-process Rust API cover theme needs.

pub mod admin_ui;
pub mod model;
pub mod storage;

pub use model::{Cart, CartLine, Catalog, Order, Product};
pub use storage::{
    cart_total, cart_user_key, ensure_catalog, get_product, get_product_by_slug, list_products,
    load_cart, load_catalog, place_order, save_cart, save_catalog,
};

use std::sync::Arc;
use wprs_php::{Key, PhpArray};
use wprs_sdk::{Plugin, PluginHost, PluginMeta, register_shortcode};

#[derive(Debug, Default, Clone, Copy)]
pub struct WprsWooPlugin;

impl WprsWooPlugin {
    pub const SLUG: &'static str = "wprs-woo";
    pub const FILE: &'static str = "wprs-woo/wprs-woo.php";
    pub const VERSION: &'static str = "0.1.0";

    pub fn plugin_meta() -> PluginMeta {
        PluginMeta::new(Self::SLUG, "WPRS Woo", Self::VERSION)
            .with_file(Self::FILE)
            .with_description(
                "Minimal WooCommerce-compatible catalog, cart, and checkout for WPRS.",
            )
            .with_author("WPRS Contributors")
            .with_text_domain(Self::SLUG)
    }
}

impl<C: PluginHost + 'static> Plugin<C> for WprsWooPlugin {
    fn meta(&self) -> PluginMeta {
        Self::plugin_meta()
    }

    fn activate(&self, cx: &mut C) {
        ensure_catalog(cx);
    }

    fn load(&self, cx: &mut C) {
        ensure_catalog(cx);
        admin_ui::register_pages(cx);
        register_shortcode(
            cx,
            "wprs_woo_products",
            Arc::new(|cx: &mut C, _atts, _content, _tag| render_products(cx)),
        );
        register_shortcode(
            cx,
            "wprs_woo_cart",
            Arc::new(|cx: &mut C, _atts, _content, _tag| render_cart(cx)),
        );
        register_shortcode(
            cx,
            "products",
            Arc::new(|cx: &mut C, atts, _content, _tag| {
                // Woo-like alias: [products limit="3"]
                let limit = php_str(atts, "limit")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(12);
                render_products_limited(cx, limit)
            }),
        );
    }
}

fn php_str(atts: &PhpArray, name: &str) -> Option<String> {
    match atts.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(wprs_php::Value::String(b)) => Some(String::from_utf8_lossy(b).into_owned()),
        Some(wprs_php::Value::Int(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_products<C: PluginHost>(cx: &mut C) -> String {
    render_products_limited(cx, 24)
}

pub fn render_products_limited<C: PluginHost>(cx: &mut C, limit: usize) -> String {
    let products = list_products(cx);
    let mut out = String::from(r#"<ul class="products columns-3 wd-products" dir="rtl">"#);
    for p in products.into_iter().take(limit) {
        out.push_str(&format!(
            r#"<li class="product type-product">
<article class="wd-product">
<h3 class="wd-entities-title"><a href="/shop/{slug}">{name}</a></h3>
<span class="price"><span class="amount">{price}</span> تومان</span>
<p class="wd-product-desc">{desc}</p>
<form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="button add_to_cart_button">افزودن به سبد</button>
</form>
</article>
</li>"#,
            slug = esc(&p.slug),
            name = esc(&p.name),
            price = esc(&p.price),
            desc = esc(&p.description),
            id = p.id,
        ));
    }
    out.push_str("</ul>");
    out
}

pub fn render_cart<C: PluginHost>(cx: &mut C) -> String {
    let key = cart_user_key(cx);
    let cart = load_cart(cx, &key);
    let catalog = load_catalog(cx);
    let mut out = String::from(r#"<div class="woocommerce-cart" dir="rtl"><table class="shop_table"><thead><tr><th>محصول</th><th>تعداد</th><th>قیمت</th></tr></thead><tbody>"#);
    for line in &cart.items {
        let name = catalog
            .find(line.product_id)
            .map(|p| p.name.as_str())
            .unwrap_or("?");
        let price = catalog
            .find(line.product_id)
            .map(|p| p.price.as_str())
            .unwrap_or("0");
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(name),
            line.quantity,
            esc(price)
        ));
    }
    let total = cart_total(cx, &cart);
    out.push_str(&format!(
        r#"</tbody></table><p class="cart-total"><strong>جمع:</strong> {total:.0} تومان</p>
<p><a class="button checkout-button" href="/checkout">ادامه جهت تسویه حساب</a></p></div>"#
    ));
    out
}

pub fn render_product_page<C: PluginHost>(cx: &mut C, slug: &str) -> Option<String> {
    let p = get_product_by_slug(cx, slug)?;
    Some(format!(
        r#"<div class="single-product" dir="rtl">
<h1 class="product_title">{name}</h1>
<p class="price"><span class="amount">{price}</span> تومان</p>
<div class="woocommerce-product-details__short-description"><p>{desc}</p></div>
<form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="single_add_to_cart_button button alt">افزودن به سبد خرید</button>
</form>
</div>"#,
        name = esc(&p.name),
        price = esc(&p.price),
        desc = esc(&p.description),
        id = p.id,
    ))
}

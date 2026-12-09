//! Admin catalog manager + JSON API endpoints via admin.php?page=wprs-woo*.

use crate::model::{Catalog, Product};
use crate::storage::{
    cart_user_key, ensure_catalog, list_products, load_cart, load_catalog, save_cart, save_catalog,
};
use std::sync::Arc;
use wprs_sdk::{
    AdminPageMeta, AdminPageRegistration, AdminPageRequest, AdminPageResponse, PluginHost,
    register_admin_page,
};

pub const ADMIN_PAGE: &str = "wprs-woo";
pub const API_PAGE: &str = "wprs-woo-api";

pub fn register_pages<C: PluginHost + 'static>(cx: &mut C) {
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: ADMIN_PAGE.into(),
                page_title: "WPRS Woo".into(),
                menu_title: "Woo".into(),
                capability: "manage_options".into(),
                icon: "dashicons-cart".into(),
                position: 56,
            },
            handler: Arc::new(handle_admin),
        },
    );
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: API_PAGE.into(),
                page_title: "Woo API".into(),
                menu_title: "Woo API".into(),
                capability: "read".into(),
                icon: "dashicons-rest-api".into(),
                position: 57,
            },
            handler: Arc::new(handle_api),
        },
    );
}

fn handle_admin<C: PluginHost>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    if !cx.host_current_user_can("manage_options") {
        return AdminPageResponse::Error {
            status: 403,
            message: "دسترسی مجاز نیست.".into(),
        };
    }
    ensure_catalog(cx);
    if req.is_post() {
        let action = req.post_str("action").unwrap_or_default();
        if action == "seed" {
            let _ = save_catalog(cx, &Catalog::with_samples());
        } else if action == "add" {
            let mut catalog = load_catalog(cx);
            let name = req.post_str("name").unwrap_or_else(|| "محصول جدید".into());
            let price = req.post_str("price").unwrap_or_else(|| "0".into());
            let id = catalog.next_id;
            catalog.next_id += 1;
            catalog.products.push(Product {
                id,
                name: name.clone(),
                slug: format!("product-{id}"),
                description: req.post_str("description").unwrap_or_default(),
                price: price.clone(),
                regular_price: price,
                sale_price: String::new(),
                stock_status: "instock".into(),
                image_url: String::new(),
                status: "publish".into(),
            });
            let _ = save_catalog(cx, &catalog);
        }
        return AdminPageResponse::Redirect(format!(
            "{}admin.php?page={ADMIN_PAGE}",
            cx.host_admin_url("")
        ));
    }

    let products = list_products(cx);
    let mut rows = String::new();
    for p in &products {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            p.id, esc(&p.name), esc(&p.slug), esc(&p.price), esc(&p.status)
        ));
    }
    AdminPageResponse::Html(format!(
        r#"<div class="wrap" dir="rtl">
<h1>کاتالوگ WPRS Woo</h1>
<p>لایه حداقلی سازگار با ووکامرس برای تم‌های WPRS. API JSON: <code>admin.php?page={API_PAGE}&amp;resource=products</code></p>
<form method="post" style="margin-bottom:1rem">
<input type="hidden" name="action" value="seed" />
<button class="button">بازنشانی محصولات نمونه</button>
</form>
<form method="post" style="margin-bottom:2rem;display:flex;gap:.5rem;flex-wrap:wrap">
<input type="hidden" name="action" value="add" />
<input name="name" placeholder="نام محصول" required />
<input name="price" placeholder="قیمت" required />
<input name="description" placeholder="توضیح" style="min-width:240px" />
<button class="button button-primary">افزودن محصول</button>
</form>
<table class="widefat striped"><thead><tr>
<th>ID</th><th>نام</th><th>اسلاگ</th><th>قیمت</th><th>وضعیت</th>
</tr></thead><tbody>{rows}</tbody></table>
</div>"#
    ))
}

fn handle_api<C: PluginHost>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    ensure_catalog(cx);
    let resource = req
        .get_str("resource")
        .or_else(|| req.post_str("resource"))
        .unwrap_or_else(|| "products".into());
    let body = match resource.as_str() {
        "products" => {
            let products = list_products(cx);
            serde_json::to_vec_pretty(&products).unwrap_or_else(|_| b"[]".to_vec())
        }
        "product" => {
            let id = req
                .get_str("id")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let product = crate::storage::get_product(cx, id);
            serde_json::to_vec_pretty(&product).unwrap_or_else(|_| b"null".to_vec())
        }
        "cart" => {
            let key = cart_user_key(cx);
            if req.is_post() {
                let mut cart = load_cart(cx, &key);
                let action = req.post_str("action").unwrap_or_default();
                let pid = req
                    .post_str("product_id")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let qty = req
                    .post_str("quantity")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);
                match action.as_str() {
                    "add" => cart.add(pid, qty),
                    "set" => cart.set_qty(pid, qty),
                    "clear" => cart.clear(),
                    _ => {}
                }
                let _ = save_cart(cx, &key, &cart);
            }
            let cart = load_cart(cx, &key);
            serde_json::to_vec_pretty(&cart).unwrap_or_else(|_| b"{}".to_vec())
        }
        other => format!(r#"{{"error":"unknown resource","resource":"{other}"}}"#).into_bytes(),
    };
    AdminPageResponse::Download {
        content_type: "application/json; charset=utf-8".into(),
        filename: format!("{resource}.json"),
        body,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

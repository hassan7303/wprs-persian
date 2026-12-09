//! Persist catalog, cart, and orders via WPRS options.

use crate::model::{
    OPTION_CART_PREFIX, OPTION_CATALOG, OPTION_ORDERS, Cart, Catalog, Order, Product,
};
use wprs_options::{OptionsContext, OptionsWriteContext};
use wprs_php::Value;
use wprs_sdk::PluginHost;

fn option_string<C: OptionsContext>(cx: &mut C, name: &str) -> Option<String> {
    match wprs_options::get(cx, name, None) {
        Ok(Value::String(bytes)) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Ok(Value::Bool(false) | Value::Null) => None,
        Ok(other) => Some(format!("{other:?}")),
        Err(_) => None,
    }
}

fn set_option_json<C: OptionsWriteContext, T: serde::Serialize>(
    cx: &mut C,
    name: &str,
    value: &T,
) -> Result<(), String> {
    let json = serde_json::to_string(value).map_err(|e| e.to_string())?;
    wprs_options::update(
        cx,
        name,
        Value::String(json.into_bytes()),
        &Value::Bool(true),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_catalog<C: OptionsContext>(cx: &mut C) -> Catalog {
    match option_string(cx, OPTION_CATALOG) {
        Some(raw) => serde_json::from_str(&raw).unwrap_or_else(|_| Catalog::with_samples()),
        None => Catalog::with_samples(),
    }
}

pub fn save_catalog<C: OptionsWriteContext + OptionsContext>(
    cx: &mut C,
    catalog: &Catalog,
) -> Result<(), String> {
    set_option_json(cx, OPTION_CATALOG, catalog)
}

pub fn ensure_catalog<C: OptionsWriteContext + OptionsContext>(cx: &mut C) {
    if option_string(cx, OPTION_CATALOG).is_none() {
        let _ = save_catalog(cx, &Catalog::with_samples());
    }
}

pub fn cart_option_key(user_key: &str) -> String {
    format!("{OPTION_CART_PREFIX}{user_key}")
}

pub fn load_cart<C: OptionsContext>(cx: &mut C, user_key: &str) -> Cart {
    let key = cart_option_key(user_key);
    match option_string(cx, &key) {
        Some(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        None => Cart::default(),
    }
}

pub fn save_cart<C: OptionsWriteContext + OptionsContext>(
    cx: &mut C,
    user_key: &str,
    cart: &Cart,
) -> Result<(), String> {
    set_option_json(cx, &cart_option_key(user_key), cart)
}

pub fn load_orders<C: OptionsContext>(cx: &mut C) -> Vec<Order> {
    match option_string(cx, OPTION_ORDERS) {
        Some(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        None => Vec::new(),
    }
}

pub fn save_orders<C: OptionsWriteContext + OptionsContext>(
    cx: &mut C,
    orders: &[Order],
) -> Result<(), String> {
    set_option_json(cx, OPTION_ORDERS, &orders)
}

pub fn cart_user_key<C: PluginHost>(cx: &mut C) -> String {
    // Guest cart keyed by site until per-session cookies are wired.
    let _ = cx;
    "guest".into()
}

pub fn list_products<C: OptionsContext>(cx: &mut C) -> Vec<Product> {
    load_catalog(cx).published().cloned().collect()
}

pub fn get_product<C: OptionsContext>(cx: &mut C, id: i64) -> Option<Product> {
    load_catalog(cx).find(id).cloned()
}

pub fn get_product_by_slug<C: OptionsContext>(cx: &mut C, slug: &str) -> Option<Product> {
    load_catalog(cx).find_slug(slug).cloned()
}

pub fn cart_total<C: OptionsContext>(cx: &mut C, cart: &Cart) -> f64 {
    let catalog = load_catalog(cx);
    cart.items.iter().fold(0.0, |acc, line| {
        let price = catalog
            .find(line.product_id)
            .map(|p| p.price.parse::<f64>().unwrap_or(0.0))
            .unwrap_or(0.0);
        acc + price * f64::from(line.quantity)
    })
}

pub fn place_order<C: OptionsWriteContext + OptionsContext>(
    cx: &mut C,
    user_key: &str,
    name: String,
    email: String,
    phone: String,
) -> Result<Order, String> {
    let cart = load_cart(cx, user_key);
    if cart.items.is_empty() {
        return Err("سبد خرید خالی است.".into());
    }
    let total = cart_total(cx, &cart);
    let mut orders = load_orders(cx);
    let id = orders.iter().map(|o| o.id).max().unwrap_or(0) + 1;
    let order = Order {
        id,
        status: "processing".into(),
        total: format!("{total:.0}"),
        customer_name: name,
        customer_email: email,
        customer_phone: phone,
        items: cart.items.clone(),
        created_at: chrono_like_now(),
    };
    orders.push(order.clone());
    save_orders(cx, &orders)?;
    let mut empty = Cart::default();
    empty.clear();
    save_cart(cx, user_key, &empty)?;
    Ok(order)
}

fn chrono_like_now() -> String {
    // Avoid extra chrono dep; stamp is informational for MVP.
    format!("ts-{}", std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0))
}

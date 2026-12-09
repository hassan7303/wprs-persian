//! Product, cart, and order models for the minimal WPRS commerce layer.

use serde::{Deserialize, Serialize};

pub const OPTION_CATALOG: &str = "wprs_woo_catalog";
pub const OPTION_ORDERS: &str = "wprs_woo_orders";
pub const OPTION_CART_PREFIX: &str = "wprs_woo_cart_";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub price: String,
    pub regular_price: String,
    pub sale_price: String,
    pub stock_status: String,
    pub image_url: String,
    pub status: String,
}

impl Product {
    pub fn sample_catalog() -> Vec<Self> {
        vec![
            Self {
                id: 1,
                name: "محصول نمونه ۱".into(),
                slug: "sample-product-1".into(),
                description: "توضیح کوتاه محصول نمونه برای تم وودمارت RTL.".into(),
                price: "450000".into(),
                regular_price: "450000".into(),
                sale_price: String::new(),
                stock_status: "instock".into(),
                image_url: String::new(),
                status: "publish".into(),
            },
            Self {
                id: 2,
                name: "محصول نمونه ۲".into(),
                slug: "sample-product-2".into(),
                description: "دومین محصول دمو برای آرشیو فروشگاه.".into(),
                price: "320000".into(),
                regular_price: "390000".into(),
                sale_price: "320000".into(),
                stock_status: "instock".into(),
                image_url: String::new(),
                status: "publish".into(),
            },
            Self {
                id: 3,
                name: "محصول نمونه ۳".into(),
                slug: "sample-product-3".into(),
                description: "سومین محصول دمو.".into(),
                price: "210000".into(),
                regular_price: "210000".into(),
                sale_price: String::new(),
                stock_status: "instock".into(),
                image_url: String::new(),
                status: "publish".into(),
            },
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct CartLine {
    pub product_id: i64,
    pub quantity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Cart {
    pub items: Vec<CartLine>,
}

impl Cart {
    pub fn add(&mut self, product_id: i64, qty: u32) {
        let qty = qty.max(1);
        if let Some(line) = self.items.iter_mut().find(|l| l.product_id == product_id) {
            line.quantity = line.quantity.saturating_add(qty);
        } else {
            self.items.push(CartLine {
                product_id,
                quantity: qty,
            });
        }
    }

    pub fn set_qty(&mut self, product_id: i64, qty: u32) {
        if qty == 0 {
            self.items.retain(|l| l.product_id != product_id);
            return;
        }
        if let Some(line) = self.items.iter_mut().find(|l| l.product_id == product_id) {
            line.quantity = qty;
        } else {
            self.items.push(CartLine {
                product_id,
                quantity: qty,
            });
        }
    }

    pub fn count(&self) -> u32 {
        self.items.iter().map(|l| l.quantity).sum()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Order {
    pub id: i64,
    pub status: String,
    pub total: String,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_phone: String,
    pub items: Vec<CartLine>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Catalog {
    pub next_id: i64,
    pub products: Vec<Product>,
}

impl Catalog {
    pub fn with_samples() -> Self {
        let products = Product::sample_catalog();
        let next_id = products.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        Self { next_id, products }
    }

    pub fn published(&self) -> impl Iterator<Item = &Product> {
        self.products.iter().filter(|p| p.status == "publish")
    }

    pub fn find(&self, id: i64) -> Option<&Product> {
        self.products.iter().find(|p| p.id == id)
    }

    pub fn find_slug(&self, slug: &str) -> Option<&Product> {
        self.products.iter().find(|p| p.slug == slug)
    }
}

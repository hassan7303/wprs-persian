//! Shop / product / cart / checkout — WooCommerce template roles from PHP WoodMart.

use crate::options::{ThemeOptions, load_options};
use crate::page_title::render_page_title;
use crate::sidebar::{page_layout_is_left, render_shop_sidebar};
use wprs_plugin_woo::Product;
use wprs_plugin_woo::storage::{
    cart_total, ensure_catalog, get_product_by_slug, list_products, load_cart, load_catalog,
    place_order, save_cart,
};
use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn shop_columns(opts: &ThemeOptions) -> u32 {
    let n = opts.i64("shop_columns", 0);
    if n > 0 {
        return n.clamp(1, 6) as u32;
    }
    match opts.str("products_columns").as_str() {
        "2" => 2,
        "4" => 4,
        "5" => 5,
        "6" => 6,
        _ => 3,
    }
}

fn product_hover(opts: &ThemeOptions) -> String {
    let h = opts.str("products_hover");
    if h.is_empty() {
        "base".into()
    } else {
        h
    }
}

fn shop_view(opts: &ThemeOptions) -> String {
    let v = opts.str("shop_view");
    if v.is_empty() {
        "grid".into()
    } else {
        v
    }
}

fn request_query_param<C: ThemeContext>(ctx: &mut C, key: &str) -> Option<String> {
    let uri = String::from_utf8_lossy(&ctx.request_uri()).into_owned();
    let q = uri.split_once('?').map(|(_, q)| q)?;
    for pair in q.split('&') {
        let mut it = pair.splitn(2, '=');
        let k = it.next()?;
        if k == key {
            return Some(it.next().unwrap_or("").to_string());
        }
    }
    None
}

pub fn render_shop_archive<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    ensure_catalog(ctx);
    let opts = load_options(ctx);
    render_page_title(ctx, &opts, "فروشگاه", "")?;

    let cols = shop_columns(&opts);
    let hover = product_hover(&opts);
    let view = request_query_param(ctx, "shop_view").unwrap_or_else(|| shop_view(&opts));
    let per_page = opts.i64("shop_per_page", 12).max(1) as usize;
    let products = list_products(ctx);
    let total = products.len();
    let left = page_layout_is_left(&opts);

    echo(
        ctx,
        r#"<div class="wd-content-area site-content woocommerce shop-content-area wd-grid-col" dir="rtl">"#,
    );

    if left {
        render_shop_sidebar(ctx, &opts)?;
    }

    echo(ctx, r#"<div class="shop-loop-head"><div class="wd-shop-tools">"#);
    let show_crumbs = match opts.get("shop_page_breadcrumbs") {
        None => true,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => s != "0" && !s.eq_ignore_ascii_case("false"),
        _ => true,
    };
    if show_crumbs {
        echo(
            ctx,
            r#"<nav class="woocommerce-breadcrumb"><a href="/">خانه</a> <span class="delimiter">/</span> فروشگاه</nav>"#,
        );
    }
    echo(
        ctx,
        &format!(
            r#"<p class="woocommerce-result-count">نمایش تمام {total} نتیجه</p></div>
<div class="wd-shop-tools">
<form class="woocommerce-ordering" method="get" action="/shop/">
<select name="orderby" class="orderby" onchange="this.form.submit()">
<option value="menu_order">مرتب‌سازی پیش‌فرض</option>
<option value="popularity">محبوبیت</option>
<option value="date">جدیدترین</option>
<option value="price">قیمت: کم به زیاد</option>
<option value="price-desc">قیمت: زیاد به کم</option>
</select>
</form>
<div class="wd-products-shop-view">
<a href="/shop/?shop_view=grid" class="shop-view grid-view{grid_on}" title="شبکه">شبکه</a>
<a href="/shop/?shop_view=list" class="shop-view list-view{list_on}" title="لیست">لیست</a>
</div></div></div>"#,
            grid_on = if view != "list" { " current-variation" } else { "" },
            list_on = if view == "list" { " current-variation" } else { "" },
        ),
    );

    // PHP: do_action( 'woodmart_shop_filters_area' ) / woodmart_shop_filters_area()
    render_shop_filters_area(ctx, &opts)?;

    let hover_effective = if view == "list" {
        "list".into()
    } else {
        hover.clone()
    };

    echo(
        ctx,
        &format!(
            r#"<div class="products-prefix wd-products"><ul class="products elements-grid wd-products-with-bg columns-{cols} wd-grid-g product-hover-{hover_effective}">"#
        ),
    );
    for p in products.into_iter().take(per_page) {
        render_product_card(ctx, &opts, &p, &hover_effective)?;
    }
    echo(ctx, "</ul></div>");

    if !left {
        render_shop_sidebar(ctx, &opts)?;
    }

    echo(ctx, "</div>");
    Ok(())
}

/// PHP `woodmart_shop_filters_area()` — classic widget/content filters strip.
fn render_shop_filters_area<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    if !opts.bool("shop_filters") {
        return Ok(());
    }
    let filters_type = {
        let t = opts.str("shop_filters_type");
        if t.is_empty() {
            "widgets".into()
        } else {
            t
        }
    };
    let custom = opts.str("shop_filters_content");
    if filters_type == "content" && custom.is_empty() {
        return Ok(());
    }

    let mut classes = String::from("filters-area wd-entry-content wd-shop-filters-area");
    if opts.bool("shop_filters_always_open") {
        classes.push_str(" wd-visible-lg");
    }
    if opts.bool("shop_filters_always_open_tablet") {
        classes.push_str(" wd-visible-md-sm");
    }
    if opts.bool("shop_filters_always_open_mobile") {
        classes.push_str(" wd-visible-sm");
    }
    if filters_type == "content" {
        classes.push_str(" custom-content");
    }

    let cols = opts.i64("shop_filters_columns", 4).clamp(1, 6);
    let spacing = opts.i64("shop_filters_spacing", 30);

    echo(ctx, &format!(r#"<div class="{classes}">"#));
    if filters_type == "content" {
        echo(
            ctx,
            &format!(r#"<div class="filters-inner-area">{custom}</div>"#, custom = esc(&custom)),
        );
    } else {
        echo(
            ctx,
            &format!(
                r#"<div class="filters-inner-area wd-grid-g" style="--wd-col-lg:{cols};--wd-gap-lg:{spacing}px;">"#
            ),
        );
        if !opts.bool("hide_sort_by") {
            echo(
                ctx,
                r#"<div class="widget woodmart-woocommerce-sort-by wd-widget"><h5 class="widget-title">مرتب‌سازی</h5>
<ul class="wd-filter-list">
<li><a href="/shop/?orderby=menu_order">پیش‌فرض</a></li>
<li><a href="/shop/?orderby=popularity">محبوبیت</a></li>
<li><a href="/shop/?orderby=date">جدیدترین</a></li>
<li><a href="/shop/?orderby=price">قیمت: کم به زیاد</a></li>
<li><a href="/shop/?orderby=price-desc">قیمت: زیاد به کم</a></li>
</ul></div>"#,
            );
        }
        if !opts.bool("hide_price_filter") {
            echo(
                ctx,
                r#"<div class="widget woodmart-price-filter wd-widget"><h5 class="widget-title">فیلتر قیمت</h5>
<form class="wd-price-filter" method="get" action="/shop/">
<label>از <input type="number" name="min_price" min="0" class="input-text" /></label>
<label>تا <input type="number" name="max_price" min="0" class="input-text" /></label>
<button type="submit" class="button">اعمال</button>
</form></div>"#,
            );
        }
        echo(
            ctx,
            r#"<div class="widget widget_product_categories wd-widget"><h5 class="widget-title">دسته‌بندی‌ها</h5>
<ul class="product-categories"><li class="cat-item"><a href="/shop/">همه محصولات</a></li></ul></div>"#,
        );
        echo(ctx, r#"<div class="wd-clear-filters"><a href="/shop/" class="button">پاک‌کردن فیلترها</a></div>"#);
        echo(ctx, "</div>");
    }
    echo(ctx, "</div>");
    Ok(())
}

fn render_product_card<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
    p: &Product,
    hover: &str,
) -> Result<(), ThemeError> {
    let slug = esc(&p.slug);
    let name = esc(&p.name);
    let price = esc(&p.price);
    let desc = esc(&p.description);
    let show_excerpt = !opts.bool("hide_product_excerpt");

    let hover_class = if hover == "list" {
        "product-list-item"
    } else {
        ""
    };
    let fade = matches!(hover, "base" | "fw-button");

    echo(
        ctx,
        &format!(
            r#"<li class="product type-product wd-product product-grid-item wd-col wd-hover-{hover} {hover_class}{fade} wd-hover-parent" data-id="{id}">
<div class="wd-product-wrapper product-wrapper">"#,
            fade = if fade { " wd-hover-with-fade" } else { "" },
            id = p.id,
        ),
    );

    match hover {
        "list" => render_hover_list(ctx, p, &slug, &name, &price, &desc, show_excerpt)?,
        "icons" | "tiled" => render_hover_icons(ctx, p, &slug, &name, &price)?,
        "standard" | "quick" | "button" | "buttons-on-hover" | "fw-button" => {
            render_hover_standard(ctx, p, &slug, &name, &price, hover)?
        }
        "info" | "info-alt" | "alt" => {
            render_hover_info(ctx, p, &slug, &name, &price, &desc, show_excerpt)?
        }
        // base / small / custom / default
        _ => render_hover_base(ctx, p, &slug, &name, &price, &desc, show_excerpt)?,
    }

    echo(ctx, "</div></li>");
    Ok(())
}

fn render_hover_base<C: ThemeContext>(
    ctx: &mut C,
    p: &Product,
    slug: &str,
    name: &str,
    price: &str,
    desc: &str,
    show_excerpt: bool,
) -> Result<(), ThemeError> {
    echo(
        ctx,
        &format!(
            r#"<div class="wd-product-card-bg content-product-imagin"></div>
<div class="wd-product-thumb product-element-top wd-quick-shop">
<a href="/shop/{slug}" class="wd-product-img-link product-image-link" aria-label="{name}">
<span class="product-image-placeholder" aria-hidden="true"></span>
</a>
<div class="wrapp-swatches"></div>
</div>
<div class="product-element-bottom product-information">
<h3 class="wd-entities-title"><a href="/shop/{slug}">{name}</a></h3>
<div class="product-rating-price"><div class="wrapp-product-price">
<span class="price"><span class="amount">{price}</span> تومان</span>
</div></div>"#
        ),
    );
    if show_excerpt && !desc.is_empty() {
        echo(
            ctx,
            &format!(r#"<div class="wd-product-card-hover fade-in-block"><div class="hover-content wd-more-desc"><div class="hover-content-inner">{desc}</div></div></div>"#),
        );
    }
    echo(
        ctx,
        &format!(
            r#"<div class="wd-bottom-actions">
<div class="wrap-wishlist-button"><a class="button wd-action-btn" href="/wishlist?add={id}" title="علاقه‌مندی">♥</a></div>
<div class="wd-add-btn wd-add-btn-replace">
<form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="button product_type_simple add_to_cart_button">افزودن به سبد</button>
</form></div>
<div class="wrap-quickview-button"><a class="button btn-quick-view" href="/shop/{slug}">نمایش سریع</a></div>
</div></div>"#,
            id = p.id,
        ),
    );
    Ok(())
}

fn render_hover_standard<C: ThemeContext>(
    ctx: &mut C,
    p: &Product,
    slug: &str,
    name: &str,
    price: &str,
    hover: &str,
) -> Result<(), ThemeError> {
    echo(
        ctx,
        &format!(
            r#"<div class="wd-product-thumb product-element-top wd-quick-shop">
<a href="/shop/{slug}" class="wd-product-img-link product-image-link" aria-label="{name}">
<span class="product-image-placeholder" aria-hidden="true"></span></a>
<div class="wd-buttons wd-pos-r-t">
<a href="/shop/{slug}" class="button btn-quick-view" title="نمایش سریع"></a>
<a href="/compare?add={id}" class="button" title="مقایسه"></a>
<a href="/wishlist?add={id}" class="button" title="علاقه‌مندی"></a>
</div></div>
<div class="product-element-bottom">
<h3 class="wd-entities-title"><a href="/shop/{slug}">{name}</a></h3>
<span class="price"><span class="amount">{price}</span> تومان</span>
<div class="wd-add-btn">
<form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="button product_type_simple add_to_cart_button">{btn}</button>
</form></div></div>"#,
            id = p.id,
            btn = if hover == "fw-button" {
                "افزودن به سبد"
            } else {
                "خرید"
            },
        ),
    );
    Ok(())
}

fn render_hover_icons<C: ThemeContext>(
    ctx: &mut C,
    p: &Product,
    slug: &str,
    name: &str,
    price: &str,
) -> Result<(), ThemeError> {
    echo(
        ctx,
        &format!(
            r#"<div class="wd-product-thumb product-element-top wd-quick-shop">
<a href="/shop/{slug}" class="wd-product-img-link product-image-link" aria-label="{name}">
<span class="product-image-placeholder" aria-hidden="true"></span></a>
<div class="wrapp-buttons"><div class="wd-buttons">
<div class="wd-add-btn wd-action-btn wd-style-icon wd-add-cart-icon">
<form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="button" aria-label="افزودن به سبد">+</button>
</form></div>
<a href="/shop/{slug}" class="button btn-quick-view" title="نمایش سریع"></a>
<a href="/compare?add={id}" class="button" title="مقایسه"></a>
<a href="/wishlist?add={id}" class="button" title="علاقه‌مندی"></a>
</div></div></div>
<div class="product-element-bottom">
<h3 class="wd-entities-title"><a href="/shop/{slug}">{name}</a></h3>
<span class="price"><span class="amount">{price}</span> تومان</span>
</div>"#,
            id = p.id,
        ),
    );
    Ok(())
}

fn render_hover_info<C: ThemeContext>(
    ctx: &mut C,
    p: &Product,
    slug: &str,
    name: &str,
    price: &str,
    desc: &str,
    show_excerpt: bool,
) -> Result<(), ThemeError> {
    echo(
        ctx,
        &format!(
            r#"<div class="wd-product-thumb product-element-top">
<a href="/shop/{slug}" class="wd-product-img-link product-image-link" aria-label="{name}">
<span class="product-image-placeholder" aria-hidden="true"></span></a>
</div>
<div class="product-element-bottom content-product-imagin">
<h3 class="wd-entities-title"><a href="/shop/{slug}">{name}</a></h3>
<span class="price"><span class="amount">{price}</span> تومان</span>"#
        ),
    );
    if show_excerpt && !desc.is_empty() {
        echo(ctx, &format!(r#"<div class="product-excerpt">{desc}</div>"#));
    }
    echo(
        ctx,
        &format!(
            r#"<div class="wd-add-btn"><form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="button add_to_cart_button">افزودن به سبد</button>
</form></div></div>"#,
            id = p.id,
        ),
    );
    Ok(())
}

fn render_hover_list<C: ThemeContext>(
    ctx: &mut C,
    p: &Product,
    slug: &str,
    name: &str,
    price: &str,
    desc: &str,
    show_excerpt: bool,
) -> Result<(), ThemeError> {
    echo(
        ctx,
        &format!(
            r#"<div class="wd-product-thumb product-element-top wd-quick-shop">
<a href="/shop/{slug}" class="wd-product-img-link product-image-link" aria-label="{name}">
<span class="product-image-placeholder" aria-hidden="true"></span></a>
<div class="wd-buttons wd-pos-r-t">
<a href="/shop/{slug}" class="button btn-quick-view" title="نمایش سریع"></a>
</div></div>
<div class="product-list-content wd-scroll">
<h3 class="wd-entities-title"><a href="/shop/{slug}">{name}</a></h3>
<span class="price"><span class="amount">{price}</span> تومان</span>"#
        ),
    );
    if show_excerpt && !desc.is_empty() {
        echo(ctx, &format!(r#"<div class="product-excerpt">{desc}</div>"#));
    }
    echo(
        ctx,
        &format!(
            r#"<div class="wd-add-btn"><form method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<button type="submit" class="button add_to_cart_button">افزودن به سبد</button>
</form></div></div>"#,
            id = p.id,
        ),
    );
    Ok(())
}

pub fn render_single_product<C: ThemeContext>(
    ctx: &mut C,
    slug: &str,
) -> Result<(), ThemeError> {
    ensure_catalog(ctx);
    let opts = load_options(ctx);
    let Some(p) = get_product_by_slug(ctx, slug) else {
        render_page_title(ctx, &opts, "محصول", "")?;
        echo(ctx, r#"<div class="container" dir="rtl"><p>محصول یافت نشد.</p></div>"#);
        return Ok(());
    };
    render_page_title(ctx, &opts, &p.name, "")?;

    let layout = opts.str("single_product_layout");
    let layout = if layout.is_empty() {
        "standard"
    } else {
        layout.as_str()
    };
    let tabs = !opts.bool("hide_product_tabs");

    echo(
        ctx,
        &format!(
            r#"<div class="wd-content-area site-content single-product woocommerce product-design-{layout}" dir="rtl"><div class="container">
<div class="product type-product product-type-simple" id="product-{id}">
<div class="row product-image-summary-wrap">
<div class="product-images col"><div class="woocommerce-product-gallery wd-carousel-container">
<span class="product-image-placeholder large" aria-hidden="true"></span>
</div></div>
<div class="summary entry-summary col">
<h1 class="product_title entry-title wd-entities-title">{name}</h1>
<p class="price"><span class="woocommerce-Price-amount amount">{price}</span> تومان</p>
<div class="woocommerce-product-details__short-description"><p>{desc}</p></div>
<form class="cart" method="get" action="/cart">
<input type="hidden" name="add-to-cart" value="{id}" />
<div class="quantity"><label class="screen-reader-text">تعداد</label>
<input type="number" name="quantity" value="1" min="1" class="input-text qty text" /></div>
<button type="submit" class="single_add_to_cart_button button alt">افزودن به سبد خرید</button>
</form>
<div class="product_meta">
<span class="sku_wrapper">شناسه: <span class="sku">{id}</span></span>
</div>
<div class="wd-product-actions wd-product-elements">
<a class="button wd-action-btn wd-wishlist-btn" href="/wishlist?add={id}">افزودن به علاقه‌مندی</a>
<a class="button wd-action-btn wd-compare-btn" href="/compare?add={id}">مقایسه</a>
</div>
"#,
            id = p.id,
            name = esc(&p.name),
            price = esc(&p.price),
            desc = esc(&p.description),
        ),
    );

    if opts.bool("products_nav") {
        echo(
            ctx,
            r#"<div class="wd-product-nav products-nav"><a class="wd-product-nav-btn" href="/shop/">← بازگشت به فروشگاه</a></div>"#,
        );
    }
    if opts.bool("product_share") || opts.get("product_share").is_none() {
        echo(
            ctx,
            r#"<div class="product-share wd-social-icons"><span>اشتراک‌گذاری</span></div>"#,
        );
    }
    echo(ctx, r#"<p class="back-to-shop"><a href="/shop/" class="button">← بازگشت به فروشگاه</a></p>"#);
    echo(ctx, "</div></div>");

    if tabs {
        echo(
            ctx,
            &format!(
                r##"<div class="woocommerce-tabs wc-tabs-wrapper wd-tabs">
<ul class="tabs wc-tabs" role="tablist">
<li class="description_tab active" role="presentation"><a href="#tab-description" role="tab">توضیحات</a></li>
<li class="additional_information_tab" role="presentation"><a href="#tab-additional" role="tab">اطلاعات بیشتر</a></li>
<li class="reviews_tab" role="presentation"><a href="#tab-reviews" role="tab">نظرات</a></li>
</ul>
<div class="woocommerce-Tabs-panel panel" id="tab-description" role="tabpanel"><p>{desc}</p></div>
<div class="woocommerce-Tabs-panel panel" id="tab-additional" role="tabpanel" hidden><p>ویژگی‌های محصول</p></div>
<div class="woocommerce-Tabs-panel panel" id="tab-reviews" role="tabpanel" hidden><p>هنوز نظری ثبت نشده است.</p></div>
</div>"##,
                desc = esc(&p.description),
            ),
        );
    }

    if !opts.bool("related_products") || opts.str("related_products") != "0" {
        let hover = product_hover(&opts);
        echo(
            ctx,
            r#"<section class="related products"><h2 class="wd-entities-title">محصولات مرتبط</h2><ul class="products columns-4 elements-grid">"#,
        );
        for rel in list_products(ctx).into_iter().filter(|x| x.id != p.id).take(4) {
            render_product_card(ctx, &opts, &rel, &hover)?;
        }
        echo(ctx, "</ul></section>");
    }

    echo(ctx, "</div></div></div>");
    Ok(())
}

pub fn handle_add_to_cart_query<C: ThemeContext>(
    ctx: &mut C,
    product_id: i64,
    qty: u32,
) -> Result<(), ThemeError> {
    let mut cart = load_cart(ctx, "guest");
    cart.add(product_id, qty.max(1));
    let _ = save_cart(ctx, "guest", &cart);
    Ok(())
}

pub fn render_cart_page<C: ThemeContext>(
    ctx: &mut C,
    add_product: Option<(i64, u32)>,
) -> Result<(), ThemeError> {
    ensure_catalog(ctx);
    let opts = load_options(ctx);
    if let Some((pid, qty)) = add_product {
        handle_add_to_cart_query(ctx, pid, qty)?;
    }
    render_page_title(ctx, &opts, "سبد خرید", "")?;

    let cart = load_cart(ctx, "guest");
    let catalog = load_catalog(ctx);
    echo(
        ctx,
        r#"<div class="wd-content-area site-content woocommerce-cart" dir="rtl"><div class="container">"#,
    );
    if cart.items.is_empty() {
        echo(
            ctx,
            r#"<div class="wc-empty-cart-message"><p class="cart-empty woocommerce-info">سبد خرید شما خالی است.</p></div>
<p class="return-to-shop"><a class="button wc-backward" href="/shop">بازگشت به فروشگاه</a></p>"#,
        );
    } else {
        echo(
            ctx,
            r#"<form class="woocommerce-cart-form" action="/cart" method="get">
<table class="shop_table shop_table_responsive cart woocommerce-cart-form__contents"><thead><tr>
<th class="product-name">محصول</th><th class="product-quantity">تعداد</th><th class="product-price">قیمت</th><th class="product-subtotal">جمع</th>
</tr></thead><tbody>"#,
        );
        for line in &cart.items {
            let name = catalog
                .find(line.product_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| format!("#{}", line.product_id));
            let price = catalog
                .find(line.product_id)
                .map(|p| p.price.clone())
                .unwrap_or_else(|| "0".into());
            let unit = price.parse::<f64>().unwrap_or(0.0);
            let sub = unit * f64::from(line.quantity);
            echo(
                ctx,
                &format!(
                    r#"<tr class="woocommerce-cart-form__cart-item cart_item">
<td class="product-name" data-title="محصول">{name}</td>
<td class="product-quantity" data-title="تعداد">{qty}</td>
<td class="product-price" data-title="قیمت">{price} تومان</td>
<td class="product-subtotal" data-title="جمع">{sub:.0} تومان</td>
</tr>"#,
                    name = esc(&name),
                    qty = line.quantity,
                    price = esc(&price),
                    sub = sub,
                ),
            );
        }
        let total = cart_total(ctx, &cart);
        echo(ctx, "</tbody></table></form>");
        echo(
            ctx,
            &format!(
                r#"<div class="cart-collaterals"><div class="cart_totals">
<h2>جمع سبد خرید</h2>
<table class="shop_table shop_table_responsive"><tr><th>جمع کل</th><td data-title="جمع کل"><strong>{total:.0} تومان</strong></td></tr></table>
<div class="wc-proceed-to-checkout"><a class="checkout-button button alt wc-forward" href="/checkout">ادامه جهت تسویه حساب</a></div>
</div></div>"#
            ),
        );
    }
    echo(ctx, "</div></div>");
    Ok(())
}

pub fn render_checkout_page<C: ThemeContext>(
    ctx: &mut C,
    posted: Option<CheckoutPost>,
) -> Result<(), ThemeError> {
    ensure_catalog(ctx);
    let opts = load_options(ctx);
    render_page_title(ctx, &opts, "تسویه حساب", "")?;
    echo(
        ctx,
        r#"<div class="wd-content-area site-content woocommerce-checkout" dir="rtl"><div class="container">
<ul class="wd-checkout-steps">
<li class="step-cart"><a href="/cart">سبد خرید</a></li>
<li class="step-checkout active">تسویه حساب</li>
<li class="step-complete">تکمیل</li>
</ul>"#,
    );

    if let Some(form) = posted {
        match place_order(ctx, "guest", form.name, form.email, form.phone) {
            Ok(order) => {
                echo(
                    ctx,
                    &format!(
                        r#"<div class="woocommerce-order"><p class="woocommerce-notice woocommerce-notice--success">سفارش <strong>#{}</strong> با موفقیت ثبت شد.</p>
<p>مبلغ: {} تومان</p>
<p><a class="button" href="/shop">ادامه خرید</a></p></div></div></div>"#,
                        order.id,
                        esc(&order.total)
                    ),
                );
                return Ok(());
            }
            Err(msg) => {
                echo(
                    ctx,
                    &format!(
                        r#"<ul class="woocommerce-error" role="alert"><li>{}</li></ul>"#,
                        esc(&msg)
                    ),
                );
            }
        }
    }

    let cart = load_cart(ctx, "guest");
    if cart.items.is_empty() {
        echo(
            ctx,
            r#"<p class="woocommerce-info">سبد خرید خالی است.</p></div></div>"#,
        );
        return Ok(());
    }
    let total = cart_total(ctx, &cart);
    echo(
        ctx,
        &format!(
            r#"<form class="checkout woocommerce-checkout checkout-form" method="get" action="/checkout" name="checkout">
<input type="hidden" name="woodmart_checkout" value="1" />
<div class="col2-set" id="customer_details">
<div class="woocommerce-billing-fields"><h3>جزئیات صورتحساب</h3>
<p class="form-row form-row-wide"><label>نام<span class="required">*</span><input name="billing_name" required autocomplete="name" /></label></p>
<p class="form-row form-row-wide"><label>ایمیل<span class="required">*</span><input type="email" name="billing_email" required autocomplete="email" /></label></p>
<p class="form-row form-row-wide"><label>تلفن<span class="required">*</span><input name="billing_phone" required autocomplete="tel" /></label></p>
</div></div>
<div id="order_review" class="woocommerce-checkout-review-order">
<h3 id="order_review_heading">سفارش شما</h3>
<p>مبلغ قابل پرداخت: <strong>{total:.0}</strong> تومان</p>
<button type="submit" class="button alt" name="woocommerce_checkout_place_order" id="place_order">ثبت سفارش</button>
</div>
</form>"#
        ),
    );
    echo(ctx, "</div></div>");
    Ok(())
}

pub fn render_account_page<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    render_page_title(ctx, &opts, "حساب کاربری", "")?;
    let login_title = {
        let t = opts.str("login_title");
        if t.is_empty() {
            "ورود".into()
        } else {
            t
        }
    };
    let reg_title = {
        let t = opts.str("reg_title");
        if t.is_empty() {
            "ثبت‌نام".into()
        } else {
            t
        }
    };
    echo(
        ctx,
        &format!(
            r#"<div class="wd-content-area site-content woocommerce-account" dir="rtl"><div class="container">
<div class="wd-customer-login wd-login-form"><h2>{login_title}</h2>
<p>{login_text}</p>
<p><a class="button" href="/wp-login.php">ورود به حساب</a></p></div>
<div class="wd-customer-register wd-register-form"><h2>{reg_title}</h2>
<p>{reg_text}</p></div>
<nav class="woocommerce-MyAccount-navigation">
<ul>
<li><a href="/cart">سبد خرید</a></li>
<li><a href="/checkout">تسویه حساب</a></li>
<li><a href="/wishlist">علاقه‌مندی‌ها</a></li>
<li><a href="/compare">مقایسه</a></li>
</ul></nav>
</div></div>"#,
            login_title = esc(&login_title),
            login_text = esc(&opts.str("login_text")),
            reg_title = esc(&reg_title),
            reg_text = esc(&opts.str("reg_text")),
        ),
    );
    Ok(())
}

pub fn render_wishlist_page<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    render_page_title(ctx, &opts, "علاقه‌مندی‌ها", "")?;
    echo(
        ctx,
        r#"<div class="wd-content-area site-content woodmart-wishlist-content" dir="rtl"><div class="container">
<p class="woocommerce-info">لیست علاقه‌مندی خالی است.</p>
<p><a class="button" href="/shop">مشاهده فروشگاه</a></p>
</div></div>"#,
    );
    Ok(())
}

pub fn render_compare_page<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    render_page_title(ctx, &opts, "مقایسه محصولات", "")?;
    echo(
        ctx,
        r#"<div class="wd-content-area site-content woodmart-compare-table" dir="rtl"><div class="container">
<p class="woocommerce-info">محصولی برای مقایسه انتخاب نشده است.</p>
<p><a class="button" href="/shop">مشاهده فروشگاه</a></p>
</div></div>"#,
    );
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CheckoutPost {
    pub name: String,
    pub email: String,
    pub phone: String,
}

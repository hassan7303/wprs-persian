//! Sidebar markup ported from PHP `sidebar.php` / shop filters.

use crate::options::ThemeOptions;
use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

/// Blog / page secondary sidebar (PHP `sidebar.php`).
pub fn render_sidebar<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
    name: &str,
) -> Result<(), ThemeError> {
    let layout = opts.str("main_layout");
    if layout == "full-width" && opts.bool("blog_hide_sidebar") {
        return Ok(());
    }
    if opts.bool("blog_hide_sidebar") && name == "sidebar-1" {
        return Ok(());
    }

    echo(
        ctx,
        r#"<aside class="wd-sidebar sidebar-container wd-grid-col" id="wd-sidebar" dir="rtl">
<div class="widget-area">
<div class="widget widget_search"><h5 class="widget-title">جستجو</h5>"#,
    );
    crate::searchform::render_search_form(ctx, "post", "جستجو…")?;
    echo(ctx, "</div>");
    echo(
        ctx,
        r#"<div class="widget widget_categories"><h5 class="widget-title">دسته‌بندی‌ها</h5>
<ul class="wd-nav"><li><a href="/">همه مطالب</a></li><li><a href="/shop">فروشگاه</a></li></ul>
</div>
</div></aside>"#,
    );
    Ok(())
}

/// Shop archive filter sidebar (subset of WooCommerce sidebar).
pub fn render_shop_sidebar<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    if opts.bool("shop_hide_sidebar") {
        return Ok(());
    }
    echo(
        ctx,
        r#"<aside id="wd-sidebar" class="wd-sidebar sidebar-container wd-grid-col" dir="rtl">
<div class="widget-area">
<div class="widget woocommerce widget_product_categories"><h5 class="widget-title">دسته‌بندی محصولات</h5>
<ul class="product-categories">
<li class="cat-item"><a href="/shop">همه محصولات</a></li>
</ul></div>
<div class="widget woocommerce widget_price_filter"><h5 class="widget-title">فیلتر قیمت</h5>
<p class="wd-filter-hint">فیلتر قیمت از گزینه‌های آرشیو اعمال می‌شود.</p>
</div>
</div></aside>"#,
    );
    Ok(())
}

pub fn page_layout_is_left(opts: &ThemeOptions) -> bool {
    matches!(
        opts.str("pages_layout").as_str(),
        "sidebar-left" | "left"
    ) || matches!(opts.str("shop_layout").as_str(), "sidebar-left" | "left")
}

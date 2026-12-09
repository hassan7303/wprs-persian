//! Classic template registration — PHP root template roles.

use crate::blog::{render_404, render_blog_loop, render_maintenance, render_singular_post};
use crate::colors::{css_variables, load_colors};
use crate::footer::render_footer_with_opts;
use crate::header::render_header;
use crate::hooks;
use crate::options::load_options;
use crate::shop::{
    CheckoutPost, render_account_page, render_cart_page, render_checkout_page,
    render_compare_page, render_shop_archive, render_single_product, render_wishlist_page,
};
use crate::toolbar::render_sticky_toolbar;
use wprs_php::PhpArray;
use wprs_theme::classic::{Templates, conditional, echo, general, head, supports, tags};
use wprs_theme::{ThemeContext, ThemeError};

pub fn register<C: ThemeContext + 'static>(templates: &mut Templates<C>) {
    templates
        .add("header", header::<C>)
        .add("footer", footer::<C>)
        .add("index", index::<C>)
        .add("single", single::<C>)
        .add("page", page::<C>)
        .add("404", not_found::<C>)
        .add("search", search::<C>)
        .add("archive", archive::<C>);
}

fn request_path<C: ThemeContext>(ctx: &mut C) -> String {
    let uri = String::from_utf8_lossy(&ctx.request_uri()).into_owned();
    let path = uri.split('?').next().unwrap_or("/");
    if path.is_empty() {
        "/".into()
    } else {
        path.to_string()
    }
}

fn query_map<C: ThemeContext>(ctx: &mut C) -> Vec<(String, String)> {
    let uri = String::from_utf8_lossy(&ctx.request_uri()).into_owned();
    let Some(q) = uri.split_once('?').map(|(_, q)| q) else {
        return Vec::new();
    };
    q.split('&')
        .filter_map(|pair| {
            let mut it = pair.splitn(2, '=');
            let k = it.next()?.to_string();
            let v = it.next().unwrap_or("").to_string();
            Some((urlencoding_decode(&k), urlencoding_decode(&v)))
        })
        .collect()
}

fn urlencoding_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = &s[i + 1..i + 3];
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn header<C: ThemeContext + 'static>(
    ctx: &mut C,
    _: &PhpArray,
) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    echo(ctx, "<!doctype html>\n<html ");
    general::language_attributes(ctx)?;
    echo(ctx, " dir=\"rtl\">\n<head>\n<meta charset=\"");
    general::bloginfo(ctx, "charset")?;
    echo(
        ctx,
        "\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<link rel=\"profile\" href=\"https://gmpg.org/xfn/11\">\n",
    );
    let colors = load_colors(ctx);
    echo(ctx, "<style id=\"woodmart-rtl-colors\">");
    echo(ctx, &css_variables(&colors));
    echo(ctx, "</style>\n");
    let browser = opts.color("android_browser_bar_color", "");
    if !browser.is_empty() {
        echo(
            ctx,
            &format!(r#"<meta name="theme-color" content="{browser}" />"#),
        );
    }
    head::wp_head(ctx)?;

    let mut body_extra = if opts.bool("dark_version") {
        " woodmart-dark".to_string()
    } else {
        String::new()
    };
    // PHP white_label_section — theme name / welcome title overrides.
    let wl_name = opts.str("white_label_theme_name");
    let wl_title = opts.str("white_label_dashboard_title");
    if opts.bool("white_label") || !wl_name.is_empty() || !wl_title.is_empty() {
        body_extra.push_str(" wd-white-label");
    }
    let wrapper = opts.str("main_layout");
    let wrapper_class = match wrapper.as_str() {
        "boxed" | "boxed-2" => " wrapper-boxed",
        _ => " wrapper-full-width",
    };
    let header_overlap = if crate::header::load_header_settings(ctx).overlap {
        " wd-header-overlap"
    } else {
        ""
    };

    echo(
        ctx,
        &format!(
            "</head>\n<body class=\"woodmart-theme woodmart-rtl wd-woodmart-rtl{body_extra}{wrapper_class}{header_overlap}\">\n"
        ),
    );
    head::wp_body_open(ctx)?;
    // PHP: do_action( 'woodmart_after_body_open' ) — includes header banner @600.
    render_header_banner(ctx, &opts)?;

    echo(
        ctx,
        r#"<div class="wd-page-wrapper website-wrapper" id="wd-page-wrapper">"#,
    );

    if opts.bool("maintenance_mode") {
        let msg = opts.str("maintenance_text");
        let msg = if msg.is_empty() {
            "سایت موقتاً در دسترس نیست."
        } else {
            msg.as_str()
        };
        render_maintenance(ctx, msg)?;
    }

    let header = crate::header::load_header(ctx);
    render_header(ctx, &header, &opts)?;

    // PHP woodmart_page_top_part():
    echo(
        ctx,
        r#"<div class="wd-page-content main-page-wrapper"><main id="main-content" class="wd-content-layout content-layout-wrapper wd-main" role="main">"#,
    );
    Ok(())
}

pub fn footer<C: ThemeContext + 'static>(
    ctx: &mut C,
    _: &PhpArray,
) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    // PHP woodmart_page_bottom_part():
    echo(ctx, "</main></div>\n");
    render_footer_with_opts(ctx, &opts)?;
    render_sticky_toolbar(ctx, &opts)?;
    echo(ctx, "</div><!-- #wd-page-wrapper -->\n");
    head::wp_footer(ctx)?;
    echo(ctx, "</body>\n</html>\n");
    Ok(())
}

fn no_args() -> PhpArray {
    PhpArray::new()
}

fn wrap_content<C: ThemeContext + 'static>(
    ctx: &mut C,
    body: impl FnOnce(&mut C) -> Result<(), ThemeError>,
) -> Result<(), ThemeError> {
    tags::get_header(ctx, None, &no_args())?;
    body(ctx)?;
    tags::get_footer(ctx, None, &no_args())?;
    Ok(())
}

fn route_shop_paths<C: ThemeContext + 'static>(
    ctx: &mut C,
    path: &str,
) -> Option<Result<(), ThemeError>> {
    if let Some(rest) = path.strip_prefix("/shop/") {
        let slug = rest.trim_matches('/');
        if !slug.is_empty() && !slug.contains('/') {
            return Some(wrap_content(ctx, |ctx| render_single_product(ctx, slug)));
        }
    }
    match path {
        "/shop" | "/shop/" => Some(wrap_content(ctx, render_shop_archive)),
        "/cart" | "/cart/" => {
            let q = query_map(ctx);
            let add = q.iter().find(|(k, _)| k == "add-to-cart").and_then(|(_, v)| {
                let id = v.parse().ok()?;
                let qty = q
                    .iter()
                    .find(|(k, _)| k == "quantity")
                    .and_then(|(_, n)| n.parse().ok())
                    .unwrap_or(1);
                Some((id, qty))
            });
            Some(wrap_content(ctx, |ctx| render_cart_page(ctx, add)))
        }
        "/checkout" | "/checkout/" => {
            let q = query_map(ctx);
            let posted = if q.iter().any(|(k, v)| k == "woodmart_checkout" && v == "1") {
                Some(CheckoutPost {
                    name: q
                        .iter()
                        .find(|(k, _)| k == "billing_name")
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default(),
                    email: q
                        .iter()
                        .find(|(k, _)| k == "billing_email")
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default(),
                    phone: q
                        .iter()
                        .find(|(k, _)| k == "billing_phone")
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default(),
                })
            } else {
                None
            };
            Some(wrap_content(ctx, |ctx| render_checkout_page(ctx, posted)))
        }
        "/my-account" | "/my-account/" => Some(wrap_content(ctx, render_account_page)),
        "/wishlist" | "/wishlist/" => Some(wrap_content(ctx, render_wishlist_page)),
        "/compare" | "/compare/" => Some(wrap_content(ctx, render_compare_page)),
        _ => None,
    }
}

pub fn index<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<(), ThemeError> {
    let path = request_path(ctx);
    if let Some(res) = route_shop_paths(ctx, &path) {
        return res;
    }
    if conditional::is_singular(ctx)? {
        return single(ctx, args);
    }
    wrap_content(ctx, |ctx| {
        let opts = load_options(ctx);
        render_blog_loop(ctx, &opts, "وبلاگ")
    })
}

pub fn single<C: ThemeContext + 'static>(
    ctx: &mut C,
    _: &PhpArray,
) -> Result<(), ThemeError> {
    wrap_content(ctx, render_singular_post)
}

pub fn page<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<(), ThemeError> {
    let path = request_path(ctx);
    if let Some(res) = route_shop_paths(ctx, &path) {
        return res;
    }
    single(ctx, args)
}

pub fn not_found<C: ThemeContext + 'static>(
    ctx: &mut C,
    _: &PhpArray,
) -> Result<(), ThemeError> {
    wrap_content(ctx, render_404)
}

pub fn search<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<(), ThemeError> {
    let q = query_map(ctx);
    if q.iter().any(|(k, v)| k == "post_type" && v == "product") {
        return wrap_content(ctx, render_shop_archive);
    }
    index(ctx, args)
}

pub fn archive<C: ThemeContext + 'static>(
    ctx: &mut C,
    args: &PhpArray,
) -> Result<(), ThemeError> {
    index(ctx, args)
}

fn after_setup<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    supports::add_theme_support(ctx, "title-tag", Vec::new())?;
    supports::add_theme_support(ctx, "post-thumbnails", Vec::new())?;
    supports::add_theme_support(ctx, "woocommerce", Vec::new())?;
    supports::add_theme_support(ctx, "html5", Vec::new())?;
    Ok(())
}

fn enqueue_assets<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let base = wprs_theme::patterns::template_directory_uri(ctx)?;
    let style = format!("{base}/style.css").into_bytes();
    head::wp_enqueue_style(
        ctx,
        "woodmart-rtl-style",
        Some(&style),
        &[],
        Some(crate::VERSION),
        "all",
    )?;
    let woodmart_rtl = format!("{base}/assets/css/style-rtl.min.css").into_bytes();
    head::wp_enqueue_style(
        ctx,
        "woodmart-style-rtl",
        Some(&woodmart_rtl),
        &["woodmart-rtl-style"],
        Some(crate::VERSION),
        "all",
    )?;
    let rtl_base = format!("{base}/assets/css/rtl-base.css").into_bytes();
    head::wp_enqueue_style(
        ctx,
        "woodmart-rtl-base",
        Some(&rtl_base),
        &["woodmart-style-rtl"],
        Some(crate::VERSION),
        "all",
    )?;
    // Classic-critical part sheets (copied from PHP css/parts).
    for (handle, file) in [
        ("woodmart-header-base-rtl", "parts/header-base-rtl.css"),
        ("woodmart-page-title", "parts/page-title.css"),
    ] {
        let href = format!("{base}/assets/css/{file}").into_bytes();
        head::wp_enqueue_style(
            ctx,
            handle,
            Some(&href),
            &["woodmart-rtl-base"],
            Some(crate::VERSION),
            "all",
        )?;
    }
    let companion = format!("{base}/assets/css/theme-rtl.css").into_bytes();
    head::wp_enqueue_style(
        ctx,
        "woodmart-rtl-companion",
        Some(&companion),
        &["woodmart-rtl-base"],
        Some(crate::VERSION),
        "all",
    )?;
    Ok(())
}

/// PHP `woodmart_header_banner()` hooked on `woodmart_after_body_open`.
fn render_header_banner<C: ThemeContext>(
    ctx: &mut C,
    opts: &crate::options::ThemeOptions,
) -> Result<(), ThemeError> {
    if !opts.bool("header_banner") {
        return Ok(());
    }
    let scheme = opts.str("header_banner_color");
    let scheme = if scheme.is_empty() { "dark" } else { scheme.as_str() };
    let mut wrap_class = format!("wd-hb-wrapp color-scheme-{scheme}");
    if !opts.bool("header_close_btn") {
        wrap_class.push_str(" wd-display");
    }
    let link = opts.str("header_banner_link");
    let content_type = opts.str("header_banner_content_type");
    let body = if content_type == "html_block" {
        opts.str("header_banner_html_block")
    } else {
        opts.str("header_banner_shortcode")
    };
    let body = if body.is_empty() {
        "بنر هدر — از تنظیمات تم ویرایش کنید.".into()
    } else {
        body
    };
    echo(ctx, &format!(r#"<div class="{wrap_class}">"#));
    echo(
        ctx,
        r#"<div class="header-banner wd-hb" role="complementary" aria-label="بنر هدر">"#,
    );
    if opts.bool("header_close_btn") {
        echo(
            ctx,
            r##"<div class="close-header-banner wd-hb-close wd-action-btn wd-style-icon wd-cross-icon">
<a href="#" rel="nofollow noopener" aria-label="بستن بنر هدر"><span class="wd-action-icon"></span></a>
</div>"##,
        );
    }
    if !link.is_empty() {
        echo(
            ctx,
            &format!(
                r#"<a href="{link}" class="header-banner-link wd-hb-link wd-fill" aria-label="لینک بنر هدر"></a>"#
            ),
        );
    }
    echo(
        ctx,
        &format!(r#"<div class="container wd-entry-content">{body}</div></div></div>"#),
    );
    Ok(())
}

pub fn setup_theme<C: ThemeContext + 'static>(ctx: &mut C) -> Result<(), ThemeError> {
    hooks::register_runtime_hooks(ctx, after_setup, enqueue_assets);
    let _ = load_colors(ctx);
    let _ = hooks::registered_count();
    Ok(())
}

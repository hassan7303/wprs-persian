//! WoodMart XTS options admin — mirrors PHP `admin.php?page=xts_theme_settings`.
//!
//! Registered by the companion `woodmart-xts` plugin (`Theme::setup` cannot
//! call `register_admin_page`).

use crate::header::{
    HeaderNode, default_header, default_header_settings, load_header, load_header_settings,
};
use crate::options::{OPTION_HEADER, ThemeOptions, load_options, options_count, save_options};
use serde_json::Value as JsonValue;
use std::sync::Arc;
use wprs_php::Value as PhpValue;
use wprs_sdk::{
    AdminPageMeta, AdminPageRegistration, AdminPageRequest, AdminPageResponse, PluginHost,
    register_admin_page,
};

/// Match PHP WoodMart slug so bookmarks / muscle memory work.
pub const ADMIN_PAGE: &str = "xts_theme_settings";

const META_JSON: &str = include_str!("../data/woodmart-options-meta.json");
const DEFAULTS_JSON: &str = include_str!("../data/woodmart-options-defaults.json");
const SECTION_TREE_JSON: &str = include_str!("../data/woodmart-section-tree.json");

#[derive(Clone)]
struct MetaItem {
    id: String,
    section: String,
    ty: String,
    name: String,
}

#[derive(Clone)]
struct TreeChild {
    id: String,
    name_fa: String,
}

#[derive(Clone)]
struct TreeParent {
    id: String,
    name_fa: String,
    has_fields: bool,
    children: Vec<TreeChild>,
}

fn meta_items() -> Vec<MetaItem> {
    let Ok(JsonValue::Array(arr)) = serde_json::from_str::<JsonValue>(META_JSON) else {
        return Vec::new();
    };
    arr.into_iter()
        .filter_map(|v| {
            let id = v.get("id")?.as_str()?.to_string();
            let section = v
                .get("section")
                .and_then(|s| s.as_str())
                .unwrap_or("other_section")
                .to_string();
            let ty = v
                .get("type")
                .and_then(|s| s.as_str())
                .unwrap_or("text_input")
                .to_string();
            let name = v
                .get("name")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            Some(MetaItem {
                id,
                section,
                ty,
                name,
            })
        })
        .collect()
}

fn section_tree() -> Vec<TreeParent> {
    let Ok(root) = serde_json::from_str::<JsonValue>(SECTION_TREE_JSON) else {
        return Vec::new();
    };
    let Some(JsonValue::Array(arr)) = root.get("tree") else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|p| {
            let id = p.get("id")?.as_str()?.to_string();
            let name_fa = p
                .get("name_fa")
                .and_then(|s| s.as_str())
                .or_else(|| p.get("name").and_then(|s| s.as_str()))?
                .to_string();
            let has_fields = p.get("has_fields").and_then(|b| b.as_bool()).unwrap_or(false);
            let children = p
                .get("children")
                .and_then(|c| c.as_array())
                .into_iter()
                .flatten()
                .filter_map(|c| {
                    Some(TreeChild {
                        id: c.get("id")?.as_str()?.to_string(),
                        name_fa: c
                            .get("name_fa")
                            .and_then(|s| s.as_str())
                            .or_else(|| c.get("name").and_then(|s| s.as_str()))?
                            .to_string(),
                    })
                })
                .collect();
            Some(TreeParent {
                id,
                name_fa,
                has_fields,
                children,
            })
        })
        .collect()
}

fn section_label_from_tree(section: &str) -> String {
    for p in section_tree() {
        if p.id == section {
            return p.name_fa;
        }
        for c in &p.children {
            if c.id == section {
                return c.name_fa.clone();
            }
        }
    }
    section.replace('_', " ")
}

fn default_section() -> String {
    "general_layout_section".into()
}

fn resolve_section(requested: &str) -> String {
    let tree = section_tree();
    for p in &tree {
        if p.id == requested {
            if p.has_fields {
                return p.id.clone();
            }
            if let Some(first) = p.children.first() {
                return first.id.clone();
            }
            return default_section();
        }
        if p.children.iter().any(|c| c.id == requested) {
            return requested.to_string();
        }
    }
    // Unknown → first leaf.
    for p in &tree {
        if let Some(c) = p.children.first() {
            return c.id.clone();
        }
        if p.has_fields {
            return p.id.clone();
        }
    }
    default_section()
}

pub fn register_pages<C: PluginHost + 'static>(cx: &mut C) {
    // Single WP admin menu entry — matches original «تنظیمات قالب» / xts_theme_settings.
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: ADMIN_PAGE.into(),
                page_title: "تنظیمات قالب".into(),
                menu_title: "تنظیمات قالب".into(),
                capability: "manage_options".into(),
                icon: "dashicons-admin-customizer".into(),
                position: 58,
            },
            handler: Arc::new(handle_options),
        },
    );
}

fn handle_options<C: PluginHost>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    if !cx.host_current_user_can("manage_options") {
        return AdminPageResponse::Error {
            status: 403,
            message: "دسترسی مجاز نیست.".into(),
        };
    }

    let panel = req
        .get_str("panel")
        .or_else(|| req.post_str("panel"))
        .unwrap_or_default();

    match panel.as_str() {
        "header" => return handle_header_builder(cx, req),
        "footer" => return handle_footer_builder(cx, req),
        "colors" => return handle_colors(cx, req),
        _ => {}
    }

    let mut opts = load_options(cx);
    let raw_section = req
        .get_str("section")
        .or_else(|| req.post_str("section"))
        .unwrap_or_else(default_section);
    let section_filter = resolve_section(&raw_section);

    if req.is_post() {
        let action = req.post_str("action").unwrap_or_default();
        if action == "save_section" {
            let meta = meta_items();
            for item in meta.iter().filter(|m| m.section == section_filter) {
                if matches!(item.ty.as_str(), "group" | "notice" | "custom" | "import" | "reset")
                {
                    continue;
                }
                if item.ty == "switcher" {
                    let checked = req.post_str(&item.id).as_deref() == Some("1");
                    opts.map
                        .insert(item.id.clone(), JsonValue::Bool(checked));
                } else if let Some(val) = req.post_str(&item.id) {
                    if item.ty == "range" {
                        if let Ok(n) = val.parse::<i64>() {
                            opts.map
                                .insert(item.id.clone(), JsonValue::Number(n.into()));
                        } else {
                            opts.map.insert(item.id.clone(), JsonValue::String(val));
                        }
                    } else {
                        opts.map.insert(item.id.clone(), JsonValue::String(val));
                    }
                }
            }
            if let Err(e) = save_options(cx, &opts) {
                return AdminPageResponse::Error {
                    status: 500,
                    message: e,
                };
            }
            return AdminPageResponse::Redirect(format!(
                "{}admin.php?page={ADMIN_PAGE}&section={}&updated=1",
                cx.host_admin_url(""),
                urlencoding_encode(&section_filter)
            ));
        }
        if action == "reset_defaults" {
            opts = ThemeOptions {
                map: serde_json::from_str(DEFAULTS_JSON).unwrap_or_default(),
            };
            let _ = save_options(cx, &opts);
            return AdminPageResponse::Redirect(format!(
                "{}admin.php?page={ADMIN_PAGE}&reset=1",
                cx.host_admin_url("")
            ));
        }
    }

    let meta = meta_items();
    let section_title = section_label_from_tree(&section_filter);
    let sidebar = render_sidebar(&section_filter);
    let mut fields = String::new();
    for item in meta.iter().filter(|m| m.section == section_filter) {
        if matches!(
            item.ty.as_str(),
            "group" | "notice" | "custom" | "import" | "reset"
        ) {
            continue;
        }
        fields.push_str(&render_field(&opts, item));
    }
    if fields.is_empty() {
        fields.push_str(
            r#"<tr><td colspan="2"><p class="description">این بخش فیلد قابل ویرایشی ندارد یا فقط کنترل‌های ویژه‌ای دارد.</p></td></tr>"#,
        );
    }

    let notice = if req.get_str("updated").as_deref() == Some("1") {
        r#"<div class="xts-notice xts-success"><p>تنظیمات ذخیره شد.</p></div>"#
    } else if req.get_str("reset").as_deref() == Some("1") {
        r#"<div class="xts-notice xts-success"><p>پیش‌فرض‌ها بازنشانی شد.</p></div>"#
    } else {
        ""
    };

    AdminPageResponse::Html(format!(
        r##"<style>
.xts-wrap{{direction:rtl;margin:20px 20px 0 0;font-family:Tahoma,Arial,sans-serif}}
.xts-topbar{{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:16px;background:#fff;border:1px solid #ddd;padding:10px 14px;border-radius:4px}}
.xts-topbar a{{text-decoration:none;color:#1d2327;padding:6px 10px;border-radius:3px}}
.xts-topbar a.xts-active,.xts-topbar a:hover{{background:#2271b1;color:#fff}}
.xts-brand{{font-weight:700;margin-left:auto;color:#333}}
.xts-layout{{display:flex;gap:0;min-height:70vh;background:#fff;border:1px solid #c3c4c7;border-radius:4px;overflow:hidden}}
.xts-sidebar{{width:260px;background:#2c3338;color:#fff;flex-shrink:0;overflow:auto}}
.xts-nav-parent{{border-bottom:1px solid #3c434a}}
.xts-nav-parent>a,.xts-nav-parent>span{{display:block;padding:12px 16px;color:#fff;text-decoration:none;font-weight:600}}
.xts-nav-parent.is-open>a,.xts-nav-parent.is-active>a{{background:#2271b1}}
.xts-nav-children{{display:none;background:#1d2327}}
.xts-nav-parent.is-open .xts-nav-children,.xts-nav-parent.is-active .xts-nav-children{{display:block}}
.xts-nav-children a{{display:block;padding:9px 16px 9px 28px;color:#c3c4c7;text-decoration:none;font-size:13px}}
.xts-nav-children a:hover,.xts-nav-children a.is-active{{background:#2271b1;color:#fff}}
.xts-content{{flex:1;padding:24px 28px;background:#f0f0f1}}
.xts-content-inner{{background:#fff;border:1px solid #c3c4c7;border-radius:4px;padding:20px 24px}}
.xts-content h2{{margin:0 0 18px;font-size:22px}}
.xts-search{{width:100%;max-width:320px;margin-bottom:16px;padding:8px 12px}}
.xts-content .form-table th{{width:220px;font-weight:600}}
.xts-actions{{display:flex;gap:10px;align-items:center;margin-top:18px}}
.xts-notice{{background:#fff;border-right:4px solid #00a32a;padding:8px 12px;margin-bottom:12px}}
@media(max-width:960px){{.xts-layout{{flex-direction:column}}.xts-sidebar{{width:100%}}}}
</style>
<div class="wrap xts-wrap" dir="rtl">
{notice}
<div class="xts-topbar">
<a class="xts-active" href="?page={ADMIN_PAGE}">تنظیمات قالب</a>
<a href="?page={ADMIN_PAGE}&panel=header">هدرساز</a>
<a href="?page={ADMIN_PAGE}&panel=footer">فوتر</a>
<a href="?page={ADMIN_PAGE}&panel=colors">رنگ‌ها</a>
<span class="xts-brand">woodmart. <small>RTL</small></span>
</div>
<div class="xts-layout">
<aside class="xts-sidebar" aria-label="منوی تنظیمات قالب">{sidebar}</aside>
<main class="xts-content">
<div class="xts-content-inner">
<input type="search" class="xts-search" placeholder="برای جستجو در تنظیمات تایپ کنید…" oninput="
var q=this.value.trim().toLowerCase();
document.querySelectorAll('.xts-content-inner .form-table tr').forEach(function(tr){{
  var t=tr.innerText.toLowerCase();
  tr.style.display=!q||t.indexOf(q)!==-1?'':'none';
}});
" />
<h2>{section_title}</h2>
<p class="description">کاتالوگ گزینه‌های XTS ({count} مورد) — ساختار منو مطابق تنظیمات قالب وودمارت.</p>
<form method="post">
<input type="hidden" name="action" value="save_section" />
<input type="hidden" name="section" value="{section}" />
<table class="form-table" role="presentation"><tbody>{fields}</tbody></table>
<div class="xts-actions">
<button type="submit" class="button button-primary">ذخیره تنظیمات</button>
</div>
</form>
<form method="post" onsubmit="return confirm('همه تنظیمات به پیش‌فرض برگردد؟');" style="margin-top:1.5rem">
<input type="hidden" name="action" value="reset_defaults" />
<button type="submit" class="button">بازنشانی همه به پیش‌فرض</button>
</form>
</div>
</main>
</div>
</div>"##,
        count = options_count(),
        section = esc(&section_filter),
        section_title = esc(&section_title),
    ))
}

fn render_sidebar(active: &str) -> String {
    let mut out = String::new();
    for parent in section_tree() {
        let child_active = parent.children.iter().any(|c| c.id == active);
        let self_active = parent.id == active || (parent.has_fields && parent.id == active);
        let is_open = child_active || self_active;
        let class = if is_open {
            "xts-nav-parent is-open is-active"
        } else {
            "xts-nav-parent"
        };

        let parent_href = if parent.has_fields && parent.children.is_empty() {
            format!("?page={ADMIN_PAGE}&section={}", urlencoding_encode(&parent.id))
        } else if let Some(first) = parent.children.first() {
            format!("?page={ADMIN_PAGE}&section={}", urlencoding_encode(&first.id))
        } else {
            format!("?page={ADMIN_PAGE}&section={}", urlencoding_encode(&parent.id))
        };

        out.push_str(&format!(
            r#"<div class="{class}"><a href="{parent_href}">{label}</a>"#,
            label = esc(&parent.name_fa),
        ));
        if !parent.children.is_empty() {
            out.push_str(r#"<div class="xts-nav-children">"#);
            for c in &parent.children {
                let active_cls = if c.id == active { " is-active" } else { "" };
                out.push_str(&format!(
                    r#"<a class="{active_cls}" href="?page={ADMIN_PAGE}&section={sec}">{label}</a>"#,
                    active_cls = active_cls,
                    sec = urlencoding_encode(&c.id),
                    label = esc(&c.name_fa),
                ));
            }
            out.push_str("</div>");
        }
        out.push_str("</div>");
    }
    out
}

fn option_label(item: &MetaItem) -> String {
    if let Some(fa) = option_label_fa(&item.id) {
        return fa;
    }
    if !item.name.is_empty() {
        return item.name.clone();
    }
    item.id.replace('_', " ").replace('-', " ")
}

fn option_label_fa(id: &str) -> Option<String> {
    Some(
        match id {
            "main_layout" | "site_width" => "عرض سایت",
            "default_header" => "هدر",
            "shop_filters" => "فیلترهای فروشگاه",
            "shop_filters_type" => "نوع محتوای فیلتر",
            "products_columns" | "shop_columns" => "تعداد ستون محصولات",
            "shop_per_page" => "تعداد محصول در صفحه",
            "products_hover" => "افکت هاور محصول",
            "shop_view" => "نمای فروشگاه (شبکه/لیست)",
            "ajax_shop" => "فروشگاه ایجکس",
            "product_design" | "single_product_layout" => "چیدمان صفحه محصول",
            "related_products" => "محصولات مرتبط",
            "product_share" => "نمایش دکمه‌های اشتراک",
            "blog_design" => "طراحی وبلاگ",
            "blog_columns" => "ستون‌های وبلاگ",
            "page_comments" => "نظرات نوشته",
            "dark_version" => "حالت تاریک",
            "maintenance_mode" => "حالت تعمیرات",
            "promo_popup" => "فعال‌سازی پاپ‌آپ تبلیغاتی",
            "promo_popup_content_type" => "نوع محتوای پاپ‌آپ",
            "popup_text" => "متن",
            "popup_html_block" => "بلاک HTML",
            "popup_event" => "نمایش پاپ‌آپ بعد از",
            "promo_timeout" => "تأخیر (ثانیه)",
            "promo_popup_hide_mobile" => "مخفی در موبایل",
            "popup_scroll" => "پس از اسکرول",
            "popup_pages" => "پس از تعداد صفحات",
            "promo_version" => "نسخه پاپ‌آپ",
            "header_banner" => "بنر هدر",
            "header_banner_shortcode" => "محتوای متنی بنر هدر",
            "header_banner_link" => "لینک بنر هدر",
            "white_label" => "وایت‌لیبل",
            "white_label_theme_name" => "نام تم",
            "white_label_dashboard_title" => "عنوان صفحه خوش‌آمد",
            "white_label_dashboard_text" => "متن صفحه خوش‌آمد",
            "sticky_toolbar" => "نوار چسبان موبایل",
            "scroll_top_btn" => "دکمه بازگشت به بالا",
            "disable_footer" => "فوتر",
            "disable_copyrights" => "کپی‌رایت",
            "copyrights" => "متن کپی‌رایت",
            "copyrights2" => "متن کپی‌رایت دوم",
            "footer-layout" => "چیدمان فوتر",
            "prefooter_area" => "ناحیه پیش‌فوتر",
            "primary-color" => "رنگ اصلی",
            "secondary-color" => "رنگ ثانویه",
            "link-color" => "رنگ لینک",
            _ => return None,
        }
        .into(),
    )
}

fn render_field(opts: &ThemeOptions, item: &MetaItem) -> String {
    let id = &item.id;
    let label = option_label(item);
    match item.ty.as_str() {
        "switcher" => {
            let checked = if opts.bool(id) { " checked" } else { "" };
            format!(
                r#"<tr><th scope="row"><label for="{id}">{label}</label></th>
<td><label><input type="checkbox" name="{id}" id="{id}" value="1"{checked} /> فعال</label>
<p class="description"><code>{id}</code></p></td></tr>"#
            )
        }
        "textarea" | "editor" => {
            let val = esc(&opts.str(id));
            format!(
                r#"<tr><th scope="row"><label for="{id}">{label}</label></th>
<td><textarea name="{id}" id="{id}" rows="4" class="large-text" style="width:100%">{val}</textarea>
<p class="description"><code>{id}</code></p></td></tr>"#
            )
        }
        "color" => {
            let val = esc(&opts.color(id, "#000000"));
            let color_val = if val.starts_with('#') && val.len() >= 4 {
                val.clone()
            } else {
                "#000000".into()
            };
            format!(
                r#"<tr><th scope="row"><label for="{id}">{label}</label></th>
<td><input type="color" name="{id}" id="{id}" value="{color_val}" /> <input type="text" name="{id}_text" value="{val}" class="regular-text" readonly />
<p class="description"><code>{id}</code></p></td></tr>"#
            )
        }
        "range" => {
            let val = opts.i64(id, 0);
            format!(
                r#"<tr><th scope="row"><label for="{id}">{label}</label></th>
<td><input type="number" name="{id}" id="{id}" value="{val}" class="small-text" />
<p class="description"><code>{id}</code></p></td></tr>"#
            )
        }
        "buttons" | "select" => {
            let val = esc(&opts.str(id));
            format!(
                r#"<tr><th scope="row"><label for="{id}">{label}</label></th>
<td><input type="text" name="{id}" id="{id}" value="{val}" class="regular-text" />
<p class="description">مقدار انتخابی — <code>{id}</code></p></td></tr>"#
            )
        }
        _ => {
            let val = esc(&opts.str(id));
            format!(
                r#"<tr><th scope="row"><label for="{id}">{label}</label></th>
<td><input type="text" name="{id}" id="{id}" value="{val}" class="regular-text" />
<p class="description"><code>{id}</code></p></td></tr>"#
            )
        }
    }
}

fn handle_colors<C: PluginHost>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    if !cx.host_current_user_can("manage_options") {
        return AdminPageResponse::Error {
            status: 403,
            message: "دسترسی مجاز نیست.".into(),
        };
    }
    let mut opts = load_options(cx);
    if req.is_post() {
        for (key, form) in [
            ("primary-color", "primary"),
            ("secondary-color", "alternative"),
            ("link-color", "link"),
            ("link-hover-color", "link_hover"),
            ("btns_default_bg", "btn_default"),
            ("btns_shop_bg", "btn_shop"),
        ] {
            if let Some(v) = req.post_str(form) {
                opts.map.insert(key.into(), JsonValue::String(v));
            }
        }
        if req.post_str("dark_version").as_deref() == Some("1") {
            opts.map
                .insert("dark_version".into(), JsonValue::Bool(true));
        } else {
            opts.map
                .insert("dark_version".into(), JsonValue::Bool(false));
        }
        let _ = save_options(cx, &opts);
        return AdminPageResponse::Redirect(format!(
            "{}admin.php?page={ADMIN_PAGE}&panel=colors&updated=1",
            cx.host_admin_url("")
        ));
    }
    let notice = if req.get_str("updated").as_deref() == Some("1") {
        r#"<div class="notice notice-success"><p>رنگ‌ها ذخیره شد.</p></div>"#
    } else {
        ""
    };
    let p = esc(&opts.color("primary-color", "#83b735"));
    let a = esc(&opts.color("secondary-color", "#fbbc34"));
    let l = esc(&opts.color("link-color", "#333333"));
    let lh = esc(&opts.color("link-hover-color", "#242424"));
    let bd = esc(&opts.color("btns_default_bg", &p));
    let bs = esc(&opts.color("btns_shop_bg", &a));
    let dark = if opts.bool("dark_version") {
        " checked"
    } else {
        ""
    };
    AdminPageResponse::Html(format!(
        r#"<div class="wrap" dir="rtl">
<h1>رنگ‌ها</h1>
{notice}
<p><a href="?page={ADMIN_PAGE}">← بازگشت به تنظیمات قالب</a></p>
<form method="post">
<table class="form-table">
<tr><th>رنگ اصلی</th><td><input type="color" name="primary" value="{p}" /></td></tr>
<tr><th>رنگ جایگزین</th><td><input type="color" name="alternative" value="{a}" /></td></tr>
<tr><th>لینک</th><td><input type="color" name="link" value="{l}" /></td></tr>
<tr><th>هاور لینک</th><td><input type="color" name="link_hover" value="{lh}" /></td></tr>
<tr><th>دکمه پیش‌فرض</th><td><input type="color" name="btn_default" value="{bd}" /></td></tr>
<tr><th>دکمه فروشگاه</th><td><input type="color" name="btn_shop" value="{bs}" /></td></tr>
<tr><th>حالت تاریک</th><td><label><input type="checkbox" name="dark_version" value="1"{dark} /> فعال</label></td></tr>
</table>
<p class="submit"><button class="button button-primary">ذخیره رنگ‌ها</button></p>
</form>
</div>"#
    ))
}

fn handle_header_builder<C: PluginHost>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    if !cx.host_current_user_can("manage_options") {
        return AdminPageResponse::Error {
            status: 403,
            message: "دسترسی مجاز نیست.".into(),
        };
    }

    if req.is_post() {
        let action = req.post_str("action").unwrap_or_default();
        if action == "reset_header" {
            let json = serde_json::to_string(&default_header()).unwrap_or_else(|_| "{}".into());
            let _ = wprs_options::update(
                cx,
                OPTION_HEADER,
                PhpValue::String(json.into_bytes()),
                &PhpValue::Bool(true),
            );
            let settings = serde_json::to_string(&default_header_settings()).unwrap_or_default();
            let _ = wprs_options::update(
                cx,
                "woodmart_rtl_header_settings",
                PhpValue::String(settings.into_bytes()),
                &PhpValue::Bool(true),
            );
            return AdminPageResponse::Redirect(format!(
                "{}admin.php?page={ADMIN_PAGE}&panel=header&reset=1",
                cx.host_admin_url("")
            ));
        }
        if action == "save_header" {
            if let Some(raw) = req.post_str("header_json") {
                match serde_json::from_str::<HeaderNode>(&raw) {
                    Ok(node) => {
                        let json = serde_json::to_string_pretty(&node).unwrap_or(raw);
                        if let Err(e) = wprs_options::update(
                            cx,
                            OPTION_HEADER,
                            PhpValue::String(json.into_bytes()),
                            &PhpValue::Bool(true),
                        ) {
                            return AdminPageResponse::Error {
                                status: 500,
                                message: e.to_string(),
                            };
                        }
                    }
                    Err(e) => {
                        return AdminPageResponse::Error {
                            status: 400,
                            message: format!("JSON هدر نامعتبر: {e}"),
                        };
                    }
                }
            }
            if let Some(raw) = req.post_str("settings_json") {
                if let Ok(v) = serde_json::from_str::<JsonValue>(&raw) {
                    let json = serde_json::to_string_pretty(&v).unwrap_or(raw);
                    let _ = wprs_options::update(
                        cx,
                        "woodmart_rtl_header_settings",
                        PhpValue::String(json.into_bytes()),
                        &PhpValue::Bool(true),
                    );
                }
            }
            return AdminPageResponse::Redirect(format!(
                "{}admin.php?page={ADMIN_PAGE}&panel=header&updated=1",
                cx.host_admin_url("")
            ));
        }
    }

    let header = load_header(cx);
    let settings = load_header_settings(cx);
    let header_json = esc(&serde_json::to_string_pretty(&header).unwrap_or_else(|_| "{}".into()));
    let settings_json =
        esc(&serde_json::to_string_pretty(&settings).unwrap_or_else(|_| "{}".into()));
    let notice = if req.get_str("updated").as_deref() == Some("1") {
        r#"<div class="notice notice-success"><p>ساختار هدر ذخیره شد.</p></div>"#
    } else if req.get_str("reset").as_deref() == Some("1") {
        r#"<div class="notice notice-success"><p>هدر به پیش‌فرض بازنشانی شد.</p></div>"#
    } else {
        ""
    };

    AdminPageResponse::Html(format!(
        r#"<div class="wrap" dir="rtl">
<h1>هدرساز</h1>
{notice}
<p><a href="?page={ADMIN_PAGE}">← بازگشت به تنظیمات قالب</a></p>
<form method="post">
<input type="hidden" name="action" value="save_header" />
<h2>ساختار هدر</h2>
<textarea name="header_json" rows="22" class="large-text code" style="width:100%;font-family:monospace;direction:ltr;text-align:left">{header_json}</textarea>
<h2>تنظیمات هدر</h2>
<textarea name="settings_json" rows="10" class="large-text code" style="width:100%;font-family:monospace;direction:ltr;text-align:left">{settings_json}</textarea>
<p class="submit"><button type="submit" class="button button-primary">ذخیره هدر</button></p>
</form>
<form method="post" onsubmit="return confirm('بازنشانی به هدر پیش‌فرض؟');">
<input type="hidden" name="action" value="reset_header" />
<button type="submit" class="button">بازنشانی پیش‌فرض</button>
</form>
</div>"#
    ))
}

fn handle_footer_builder<C: PluginHost>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    if !cx.host_current_user_can("manage_options") {
        return AdminPageResponse::Error {
            status: 403,
            message: "دسترسی مجاز نیست.".into(),
        };
    }

    let footer_ids = [
        "disable_footer",
        "footer_content_type",
        "footer-layout",
        "footer-style",
        "collapse_footer_widgets",
        "footer_html_block",
        "disable_copyrights",
        "copyrights",
        "copyrights2",
        "copyrights-layout",
        "prefooter_content_type",
        "prefooter_area",
        "prefooter_html_block",
        "scroll_top_btn",
    ];

    let mut opts = load_options(cx);
    if req.is_post() {
        for id in footer_ids {
            if id.starts_with("disable_")
                || id == "collapse_footer_widgets"
                || id == "scroll_top_btn"
            {
                let checked = req.post_str(id).as_deref() == Some("1");
                opts.map.insert(id.into(), JsonValue::Bool(checked));
            } else if let Some(val) = req.post_str(id) {
                opts.map.insert(id.into(), JsonValue::String(val));
            }
        }
        let _ = save_options(cx, &opts);
        return AdminPageResponse::Redirect(format!(
            "{}admin.php?page={ADMIN_PAGE}&panel=footer&updated=1",
            cx.host_admin_url("")
        ));
    }

    let notice = if req.get_str("updated").as_deref() == Some("1") {
        r#"<div class="notice notice-success"><p>تنظیمات فوتر ذخیره شد.</p></div>"#
    } else {
        ""
    };

    let mut fields = String::new();
    let meta = meta_items();
    for id in footer_ids {
        if let Some(item) = meta.iter().find(|m| m.id == id) {
            fields.push_str(&render_field(&opts, item));
        } else {
            let item = MetaItem {
                id: id.into(),
                section: "footer_section".into(),
                ty: if id.starts_with("disable_") || id == "scroll_top_btn" {
                    "switcher".into()
                } else {
                    "text_input".into()
                },
                name: id.replace('_', " ").replace('-', " "),
            };
            fields.push_str(&render_field(&opts, &item));
        }
    }

    AdminPageResponse::Html(format!(
        r#"<div class="wrap" dir="rtl">
<h1>فوتر</h1>
{notice}
<p><a href="?page={ADMIN_PAGE}&section=footer_section">بخش فوتر در تنظیمات قالب ←</a>
 · <a href="?page={ADMIN_PAGE}">بازگشت</a></p>
<form method="post">
<table class="form-table" role="presentation"><tbody>{fields}</tbody></table>
<p class="submit"><button type="submit" class="button button-primary">ذخیره فوتر</button></p>
</form>
</div>"#
    ))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn urlencoding_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

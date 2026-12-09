//! Footer / prefooter / copyrights — PHP `footer.php` + `sidebar-footer.php`.

use crate::options::{ThemeOptions, load_options};
use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

pub fn render_footer<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let opts = load_options(ctx);
    render_footer_with_opts(ctx, &opts)
}

pub fn render_footer_with_opts<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    // PHP: woodmart_page_bottom_part closes </main>; templates.rs closes content wrapper.
    render_prefooter(ctx, opts)?;

    let scheme = opts.str("footer-style");
    let scheme_class = if scheme.is_empty() {
        String::new()
    } else {
        format!(" color-scheme-{scheme}")
    };

    echo(
        ctx,
        &format!(r#"<footer class="wd-footer footer-container{scheme_class}" dir="rtl">"#),
    );

    // PHP: disable_footer option inverted naming — when true, footer widgets show.
    let show_widgets = match opts.get("disable_footer") {
        None => true,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => s != "0" && !s.eq_ignore_ascii_case("false"),
        _ => true,
    };

    if show_widgets {
        let layout = opts.str("footer-layout");
        let cols = match layout.as_str() {
            "1" | "one-column" => 1,
            "2" | "2-1" | "1-2" | "two-columns" => 2,
            "4" | "1-1-1-1" | "four-columns" => 4,
            "5" | "1-1-1-1-1" => 5,
            "6" | "1-1-1-1-1-1" => 6,
            _ => 3,
        };
        echo(
            ctx,
            r#"<div class="container main-footer"><aside class="footer-sidebar widget-area wd-grid-g" style="--wd-col-lg:12;--wd-gap-lg:30px;--wd-gap-sm:20px;">"#,
        );
        for i in 1..=cols {
            echo(
                ctx,
                &format!(
                    r#"<div class="footer-column footer-column-{i} wd-grid-col"><h4 class="widget-title">ستون فوتر {i}</h4><p>ویجت‌های فوتر از گزینه‌های تم بارگذاری می‌شوند.</p></div>"#
                ),
            );
        }
        echo(ctx, "</aside></div>");
    }

    let show_copy = match opts.get("disable_copyrights") {
        None => true,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => s != "0" && !s.eq_ignore_ascii_case("false"),
        _ => true,
    };

    if show_copy {
        let copy_layout = opts.str("copyrights-layout");
        let copy_layout = if copy_layout.is_empty() {
            "centered"
        } else {
            copy_layout.as_str()
        };
        let copy1 = opts.str("copyrights");
        let copy1 = if copy1.is_empty() {
            "© وودمارت RTL — تمامی حقوق برای این سایت محفوظ است.".into()
        } else {
            copy1
        };
        let copy2 = opts.str("copyrights2");
        echo(
            ctx,
            &format!(
                r#"<div class="wd-copyrights copyrights-wrapper wd-layout-{copy_layout}"><div class="container wd-grid-g">
<div class="wd-col-start reset-last-child"><p>{copy1}</p></div>"#
            ),
        );
        if !copy2.is_empty() {
            echo(
                ctx,
                &format!(r#"<div class="wd-col-end reset-last-child">{copy2}</div>"#),
            );
        }
        echo(ctx, "</div></div>");
    }

    echo(ctx, "</footer>\n");

    // PHP: <div class="wd-close-side wd-fill"></div>
    echo(ctx, r#"<div class="wd-close-side wd-fill"></div>"#);

    if opts.bool("scroll_top_btn") || opts.get("scroll_top_btn").is_none() {
        echo(
            ctx,
            r##"<a href="#" class="scrollToTop wd-scroll-top" aria-label="بازگشت به بالا" style="display:none">↑</a>"##,
        );
    }

    // PHP promo_popup_section — classic subset of woodmart promo popup.
    if opts.bool("promo_popup") {
        let content_type = opts.str("promo_popup_content_type");
        let body = if content_type == "html_block" {
            opts.str("popup_html_block")
        } else {
            opts.str("popup_text")
        };
        let body = if body.is_empty() {
            "پیشنهاد ویژه — محتوای پاپ‌آپ از تنظیمات تم.".into()
        } else {
            body
        };
        let scheme = opts.str("popup_color_scheme");
        let scheme_class = if scheme.is_empty() {
            String::new()
        } else {
            format!(" color-scheme-{scheme}")
        };
        let hide_mobile = if opts.bool("promo_popup_hide_mobile") {
            " wd-hide-md"
        } else {
            ""
        };
        echo(
            ctx,
            &format!(
                r#"<div class="wd-popup wd-promo-popup mfp-hide{scheme_class}{hide_mobile}" id="wd-promo-popup" dir="rtl" data-event="{event}" hidden>
<div class="wd-popup-inner"><div class="wd-popup-content">{body}</div>
<button type="button" class="button wd-close-popup" onclick="this.closest('.wd-promo-popup').hidden=true">بستن</button>
</div></div>"#,
                event = {
                    let e = opts.str("popup_event");
                    if e.is_empty() {
                        "time".into()
                    } else {
                        e
                    }
                },
                body = body,
            ),
        );
    }

    echo(
        ctx,
        r#"<script src="/wp-content/themes/woodmart-rtl/assets/js/theme.js" defer></script>"#,
    );
    Ok(())
}

fn render_prefooter<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
) -> Result<(), ThemeError> {
    let content_type = opts.str("prefooter_content_type");
    let area = opts.str("prefooter_area");
    if content_type == "html_block" {
        let block = opts.str("prefooter_html_block");
        if block.is_empty() {
            return Ok(());
        }
        echo(
            ctx,
            &format!(
                r#"<div class="wd-prefooter"><div class="container wd-entry-content">{block}</div></div>"#
            ),
        );
        return Ok(());
    }
    if area.is_empty() {
        return Ok(());
    }
    echo(
        ctx,
        &format!(
            r#"<div class="wd-prefooter"><div class="container wd-entry-content">{area}</div></div>"#
        ),
    );
    Ok(())
}

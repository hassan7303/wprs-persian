//! Page title / breadcrumb — PHP `woodmart_show_page_title`.

use crate::options::ThemeOptions;
use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_page_title<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
    title: &str,
    subtitle: &str,
) -> Result<(), ThemeError> {
    if opts.bool("disable_page_title") {
        return Ok(());
    }
    let design = opts.str("page_title_design");
    let size = opts.str("page_title_size");
    let color_scheme = opts.str("page_title_color");
    let show_breadcrumbs = !opts.bool("disable_breadcrumbs");

    let design = if design.is_empty() { "default" } else { design.as_str() };
    let size = if size.is_empty() { "default" } else { size.as_str() };
    let color = if color_scheme.is_empty() {
        "dark"
    } else {
        color_scheme.as_str()
    };

    let classes = format!(
        "wd-page-title page-title page-title-{design} title-size-{size} color-scheme-{color}"
    );

    echo(
        ctx,
        &format!(r#"<div class="{classes}" dir="rtl"><div class="container wd-page-title-content">"#),
    );
    echo(
        ctx,
        &format!(
            r#"<h1 class="entry-title title wd-entities-title">{}</h1>"#,
            esc(title)
        ),
    );
    if !subtitle.is_empty() {
        echo(
            ctx,
            &format!(
                r#"<div class="title-subtitle">{}</div>"#,
                esc(subtitle)
            ),
        );
    }
    if show_breadcrumbs {
        echo(
            ctx,
            &format!(
                r#"<div class="wd-breadcrumbs breadcrumbs" typeof="BreadcrumbList"><a href="/">خانه</a> <span class="delimiter">/</span> <span class="current">{}</span></div>"#,
                esc(title)
            ),
        );
    }
    echo(ctx, "</div></div>\n");
    Ok(())
}

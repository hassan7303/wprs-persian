//! Blog / archive / search — PHP `content.php` + `index.php` loop roles.

use crate::options::ThemeOptions;
use crate::page_title::render_page_title;
use crate::searchform::render_search_form;
use crate::sidebar::{page_layout_is_left, render_sidebar};
use wprs_theme::classic::{echo, general, post};
use wprs_theme::{ThemeContext, ThemeError};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Home / blog index body (inside header/footer wrapper).
pub fn render_blog_loop<C: ThemeContext>(
    ctx: &mut C,
    opts: &ThemeOptions,
    heading: &str,
) -> Result<(), ThemeError> {
    render_page_title(ctx, opts, heading, "")?;

    let design = opts.str("blog_design");
    let design_class = if design.is_empty() {
        "blog-design-default"
    } else {
        design.as_str()
    };
    let cols = match opts.str("blog_columns").as_str() {
        "2" => 2,
        "3" => 3,
        "4" => 4,
        _ => 1,
    };
    let left = page_layout_is_left(opts);

    echo(
        ctx,
        r#"<div class="wd-content-area site-content wd-blog-content wd-grid-col" dir="rtl">"#,
    );
    if left {
        render_sidebar(ctx, opts, "sidebar-1")?;
    }

    echo(
        ctx,
        &format!(r#"<div class="blog-posts {design_class} blog-columns-{cols} wd-blog-holder">"#),
    );

    if post::have_posts(ctx)? {
        post::each_post(ctx, |ctx| {
            echo(
                ctx,
                r#"<article class="blog-post-loop post-article wd-post post post-loop">"#,
            );
            let _ = post::the_post_thumbnail(ctx, b"large", &[]);
            let link = post::get_permalink(ctx)?;
            let link = general::esc_url(ctx, &link)?;
            let before = [
                b"<h2 class=\"wd-entities-title post-title wd-post-title\"><a href=\"".as_slice(),
                &link,
                b"\">",
            ]
            .concat();
            post::the_title(ctx, &before, b"</a></h2>")?;

            echo(ctx, r#"<div class="wd-post-meta entry-meta">"#);
            if let Ok(date) = post::get_the_date(ctx, "") {
                let d = String::from_utf8_lossy(&date);
                if !d.is_empty() {
                    echo(
                        ctx,
                        &format!(r#"<div class="wd-post-date wd-style-default"><time class="published">{d}</time></div>"#),
                    );
                }
            }
            echo(ctx, "</div>");

            echo(ctx, r#"<div class="entry-content wd-entry-content">"#);
            post::the_excerpt(ctx)?;
            echo(ctx, "</div>");
            echo(
                ctx,
                &format!(
                    r#"<a class="btn btn-color-primary btn-style-link btn-read-more" href="{}">ادامه مطلب</a>"#,
                    String::from_utf8_lossy(&link)
                ),
            );
            echo(ctx, "</article>");
            Ok(())
        })?;
    } else {
        echo(
            ctx,
            r#"<div class="wd-empty-blog"><header class="page-header"><h3 class="title">مطلبی پیدا نشد</h3></header>
<p>مطلبی پیدا نشد.</p>"#,
        );
        render_search_form(ctx, "post", "جستجو…")?;
        echo(
            ctx,
            r#"<p><a class="button" href="/shop">مشاهده فروشگاه</a></p></div>"#,
        );
    }

    echo(ctx, "</div>");
    if !left {
        render_sidebar(ctx, opts, "sidebar-1")?;
    }
    echo(ctx, "</div>");
    Ok(())
}

pub fn render_singular_post<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    let opts = crate::options::load_options(ctx);
    let left = page_layout_is_left(&opts);

    echo(
        ctx,
        r#"<div class="wd-content-area site-content wd-grid-col" dir="rtl">"#,
    );
    if left {
        render_sidebar(ctx, &opts, "sidebar-1")?;
    }

    if post::have_posts(ctx)? {
        post::each_post(ctx, |ctx| {
            echo(
                ctx,
                r#"<article class="wd-single post-single-content post post-single-page">
<header class="wd-single-post-header">"#,
            );
            post::the_title(
                ctx,
                b"<h1 class=\"entry-title wd-entities-title wd-post-title title\">",
                b"</h1>",
            )?;
            echo(ctx, r#"<div class="wd-post-meta">"#);
            if let Ok(date) = post::get_the_date(ctx, "") {
                let d = String::from_utf8_lossy(&date);
                if !d.is_empty() {
                    echo(
                        ctx,
                        &format!(
                            r#"<div class="wd-post-date wd-style-default"><time class="published">{d}</time></div>"#
                        ),
                    );
                }
            }
            echo(ctx, "</div></header>");
            let _ = post::the_post_thumbnail(ctx, b"large", &[]);
            echo(ctx, r#"<div class="entry-content wd-entry-content">"#);
            post::the_content(ctx, None)?;
            echo(ctx, "</div>");

            // PHP comments.php — classic comments area when page_comments enabled.
            let show_comments = match opts.get("page_comments") {
                None => true,
                Some(serde_json::Value::Bool(b)) => *b,
                Some(serde_json::Value::String(s)) => {
                    s != "0" && !s.eq_ignore_ascii_case("false")
                }
                Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(1) != 0,
                _ => true,
            };
            if show_comments {
                echo(
                    ctx,
                    r##"<div id="comments" class="comments-area wd-single-post-comments">
<h2 class="comments-title">نظرات</h2>
<ol class="comment-list"></ol>
<div class="comment-respond wd-post-comments-form">
<h3 class="comment-reply-title">دیدگاه خود را بنویسید</h3>
<form class="comment-form" method="post" action="#">
<p class="comment-form-comment"><label for="comment">دیدگاه</label>
<textarea id="comment" name="comment" cols="45" rows="5" required></textarea></p>
<p class="form-submit"><button type="submit" class="submit button">ارسال دیدگاه</button></p>
</form></div>
</div>"##,
                );
            }
            echo(ctx, "</article>");
            Ok(())
        })?;
    }

    if !left {
        render_sidebar(ctx, &opts, "sidebar-1")?;
    }
    echo(ctx, "</div>");
    Ok(())
}

pub fn render_404<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    echo(
        ctx,
        r#"<div class="wd-content-area site-content" dir="rtl">
<header class="page-header"><h3 class="title">یافت نشد</h3></header>
<div class="page-content">
<h1>این کمی خجالت‌آور است، این‌طور نیست؟</h1>
<p>به نظر می‌رسد چیزی در این آدرس پیدا نشد. شاید جستجو کمک کند؟</p>"#,
    );
    render_search_form(ctx, "post", "جستجو…")?;
    echo(ctx, "</div></div>");
    Ok(())
}

pub fn render_maintenance<C: ThemeContext>(ctx: &mut C, message: &str) -> Result<(), ThemeError> {
    echo(
        ctx,
        &format!(
            r#"<div class="wd-maintenance" dir="rtl"><div class="container">
<h1>حالت تعمیرات</h1><p>{}</p>
</div></div>"#,
            esc(message)
        ),
    );
    Ok(())
}

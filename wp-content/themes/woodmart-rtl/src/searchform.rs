//! Search form — PHP `searchform.php` / `woodmart_search_form()`.

use wprs_theme::classic::echo;
use wprs_theme::{ThemeContext, ThemeError};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_search_form<C: ThemeContext>(
    ctx: &mut C,
    post_type: &str,
    placeholder: &str,
) -> Result<(), ThemeError> {
    let ph = esc(placeholder);
    let pt = esc(post_type);
    echo(
        ctx,
        &format!(
            r#"<form role="search" method="get" class="searchform wd-search-form" action="/" dir="rtl">
<div class="wd-search-form-inner">
<label class="screen-reader-text" for="wd-search-field">جستجو برای:</label>
<input type="search" id="wd-search-field" class="search-field" placeholder="{ph}" value="" name="s" />
<input type="hidden" name="post_type" value="{pt}" />
<button type="submit" class="searchsubmit wd-search-submit">جستجو</button>
</div>
</form>"#
        ),
    );
    Ok(())
}

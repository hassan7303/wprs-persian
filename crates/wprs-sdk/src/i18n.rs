//! Minimal localization helpers for compiled-in Rust plugins.
//!
//! Plugins declare a [`crate::PluginMeta::text_domain`], then load catalogs from
//! `wp-content/languages/` (or `languages/plugins/`) without PHP.
//!
//! Missing translations return the original English msgid (WordPress parity).

use std::path::Path;
use std::sync::Arc;
use wprs_i18n::{LoadedLocale, MoCatalog, TextdomainKind, load_default_locale, load_textdomain};
use wprs_options::OptionsContext;
use wprs_php::Value;

/// Read the site locale from the `WPLANG` option (`en_US` when empty).
pub fn site_locale<C: OptionsContext>(ctx: &mut C) -> String {
    match wprs_options::get(ctx, "WPLANG", None) {
        Ok(Value::String(bytes)) => {
            let s = String::from_utf8_lossy(&bytes);
            let trimmed = s.trim();
            if trimmed.is_empty() {
                "en_US".into()
            } else {
                trimmed.to_owned()
            }
        }
        _ => "en_US".into(),
    }
}

/// Load the default (core) locale bundle for `lang_dir` + site locale.
pub fn load_site_locale(lang_dir: Option<&Path>, locale: &str) -> Arc<LoadedLocale> {
    load_default_locale(lang_dir, locale)
}

/// Load a plugin textdomain `.mo` catalog (`{domain}-{locale}.mo`).
pub fn load_plugin_textdomain(
    lang_dir: Option<&Path>,
    domain: &str,
    locale: &str,
) -> Arc<MoCatalog> {
    load_textdomain(lang_dir, domain, locale, TextdomainKind::Plugin)
}

/// `__()` against a loaded catalog.
pub fn translate(catalog: &MoCatalog, msgid: &str) -> String {
    catalog.translate(msgid, None).to_owned()
}

/// `_x()` contextual translate.
pub fn translate_with_context(catalog: &MoCatalog, msgid: &str, context: &str) -> String {
    catalog.translate(msgid, Some(context)).to_owned()
}

/// `_n()` plural translate.
pub fn translate_plural(catalog: &MoCatalog, singular: &str, plural: &str, count: i64) -> String {
    catalog
        .translate_plural(singular, plural, count, None)
        .to_owned()
}

/// Convenience: translate using the site default domain.
pub fn translate_default(lang_dir: Option<&Path>, locale: &str, msgid: &str) -> String {
    let loaded = load_site_locale(lang_dir, locale);
    translate(&loaded.catalog, msgid)
}

/// Whether the loaded locale is RTL.
pub fn is_rtl(loaded: &LoadedLocale) -> bool {
    loaded.wp_locale.is_rtl()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wprs_i18n::MoCatalog;

    #[test]
    fn missing_catalog_returns_msgid() {
        let cat = MoCatalog::default();
        assert_eq!(translate(&cat, "Hello"), "Hello");
        assert_eq!(translate_plural(&cat, "one", "many", 2), "many");
        assert_eq!(
            translate_with_context(&cat, "Post", "noun"),
            "Post"
        );
    }
}

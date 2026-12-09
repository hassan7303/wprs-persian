# Persian localization (`fa_IR`) for WPRS

## Enable Persian

1. Ensure language packs exist under `wp-content/languages/` (shipped in this repo):
   - `fa_IR.mo`, `admin-fa_IR.mo`, JED `fa_IR-*.json`, …
2. Set the site option `WPLANG` to `fa_IR`:
   - **Admin:** Settings → General → Site Language (shown when packs are installed)
   - **SQL:** `UPDATE wp_options SET option_value='fa_IR' WHERE option_name='WPLANG';`
   - **REST:** settings `language` field
3. Reload the site. No binary rebuild is required.

Switch back to English by clearing `WPLANG` (empty / `en_US`).

## How packs load

```text
WPLANG=fa_IR
  → wprs-feeds::i18n / wprs-i18n::load_default_locale
  → wp-content/languages/fa_IR.mo
  → admin merges admin-fa_IR.mo
  → WpLocale reads “text direction” → rtl
  → HTML: <html dir="rtl" lang="fa-IR">
```

Caches invalidate when `.mo` mtime changes.

## Update / contribute translations

1. Prefer official GlotPress Persian strings: https://translate.wordpress.org/locale/fa/default/
2. Glossary: https://translate.wordpress.org/locale/fa/default/glossary/
3. Reference copies and attribution: `i18n/reference/wordpress-fa/SOURCE.md`
4. Rebuild `.mo` from `.po` with `msgfmt` when you edit PO files.
5. WPRS-specific msgids (not in WordPress) should be added to a supplemental catalog later; missing strings fall back to English msgids.

## RTL architecture

- Document `dir` / `lang` from `language_attributes()` (`crates/wprs-feeds/src/i18n.rs`).
- Admin sets `styles.text_direction` and `isRtl`; concat and non-concat style tags honor `rtl=replace`.
- Block editor settings pass `isRTL` from the active locale (not hardcoded).
- Classic themes: `wp_style_add_rtl` marks handles; printing swaps `.css` → `-rtl.css`.

## Numbers and calendar

| Feature | Status |
|---------|--------|
| Persian digit helpers | `wprs_formatting::persian::{to_persian_digits,to_latin_digits}` |
| Forced Persian digits site-wide | **Not** default — call helpers / future option |
| Jalali calendar | **Deferred** — dates stay Gregorian in storage; see implementation report |

## Plugin translation API (`wprs-sdk`)

```rust
use wprs_sdk::prelude::*;

let locale = site_locale(cx);
let catalog = load_plugin_textdomain(Some(Path::new("wp-content/languages")), "my-plugin", &locale);
let label = translate(&catalog, "Hello");
```

See `crates/wprs-sdk/src/i18n.rs`.

## Known limitations

- WordPress PO/MO coverage ≠ 100% of WPRS-only strings.
- Jalali UI not implemented.
- Site Language download from wordpress.org remains disabled (installed packs only).
- Some theme blocks historically refuse non-`en_US` paths; report leftovers as they appear.

# Persian Localization Status Audit

**Date:** 2026-12-09  
**Mode:** Read-only (no file edits except this report; no `cargo`; no crates.io; no Git mutations; no service restarts)  
**Trees inspected:** `/home/hassan/project/wprs-src` (source) and live deploy evidence via HTTP/DB/filesystem under `/home/hassan/project/www/personal/wprs`

## Evidence channels (do not conflate)

| Channel | What it proves |
|---------|----------------|
| **A. Live smoke** | Behavior of the **currently running** Docker `wprs` binary (`/usr/local/bin/wprs` dated Dec 4, official release) + packs on disk + `WPLANG` |
| **B. Source inspection** | Code present in the working tree (may **not** be in the running binary until rebuild) |
| **C. Automated tests** | **Not claimed.** `cargo test` / `cargo check` were previously blocked by crates.io/`mimalloc`/cache locks. This audit did not re-run them. |

**Critical deployment fact:** `strings` on the running binary found **no** symbols/strings for `rtl_replace`, `is_arabic_script`, `search_normalize`, or `load_textdomain`. Therefore core Rust fixes listed below are **source-only** relative to production until the image is rebuilt from this tree.

---

## Requirement matrix

| # | Requirement | Classification | Live smoke (A) | Source (B) | Notes |
|---|-------------|----------------|----------------|------------|-------|
| 1 | Persian locale registration & language-pack loading | **IMPLEMENTED AND VERIFIED BY LIVE SMOKE TEST** | Yes | Yes | See §1 |
| 2 | Translation coverage (admin + frontend) | **PARTIALLY IMPLEMENTED** | Partial front/login | Packs present | See §2 |
| 3 | HTML `lang="fa-IR"` and `dir="rtl"` | **IMPLEMENTED AND VERIFIED BY LIVE SMOKE TEST** | Yes | Yes (pre-existing + packs) | See §3 |
| 4 | Block Editor RTL behavior | **IMPLEMENTED BUT NOT TESTED** | No | Yes | See §4 — needs rebuilt binary + editor session |
| 5 | Classic theme RTL stylesheet handling | **IMPLEMENTED BUT NOT TESTED** | No | Yes | See §5 |
| 6 | Persian Unicode slug generation | **IMPLEMENTED BUT NOT TESTED** | No | Yes | See §6 |
| 7 | Persian text normalization & ZWNJ | **PARTIALLY IMPLEMENTED** | No | Helpers only | See §7 — not wired into search |
| 8 | Persian digit formatting | **PARTIALLY IMPLEMENTED** | No | Helpers only | See §8 — no site option / call sites |
| 9 | Jalali calendar support | **NOT IMPLEMENTED** | No | No matches | See §9 |
| 10 | Plugin SDK translation API | **IMPLEMENTED BUT NOT TESTED** | No | Yes | See §10 |
| 11 | English LTR regression risks | **PARTIALLY IMPLEMENTED** | Not re-checked en_US | Paths preserve en_US | See §11 |
| 12 | Translation fallback behavior | **IMPLEMENTED AND VERIFIED BY LIVE SMOKE TEST** (runtime) / source confirms | Yes (missing → English msgid still renders site) | Yes | See §12 |

---

## 1. Persian locale registration and language-pack loading

**Classification: IMPLEMENTED AND VERIFIED BY LIVE SMOKE TEST**

### Live smoke
- DB: `WPLANG = fa_IR`
- Packs on deploy mount: `/home/hassan/project/www/personal/wprs/data/languages/fa_IR.mo` (and siblings)
- Front HTML Persian labels after enabling packs (e.g. «خوراک»)

### Source
- Runtime load path unchanged in spirit: `wprs-feeds` / `wprs-i18n::load_default_locale` → `{lang_dir}/{locale}.mo`
- Shipped packs under `wp-content/languages/` (allowlisted in `.gitignore`)
- `deploy/dist.sh` no longer deletes `wp-content/languages` from release staging (lines ~313–316)
- Settings UI row for Site Language when installed locales exist: `options_general.rs` ~361–372
- New `load_textdomain` for plugin/theme domains: `wprs-i18n/src/cache.rs` ~173+

### Gap
- Running binary does not include new `load_textdomain` API; default-domain loading used by live smoke is the pre-existing release behavior.

---

## 2. Actual translation coverage (admin + frontend)

**Classification: PARTIALLY IMPLEMENTED**

### Live smoke
- **Frontend:** Persian feed titles («خوراک», «خوراک دیدگاه‌ها») observed on `http://wprs.local/`
- **Auth:** Login title contains «ورود» with `dir="rtl"` / `lang="fa-IR"`
- **Admin dashboard / block editor / settings screens:** not systematically crawled in this audit

### Source / assets
- Catalogs present: `fa_IR.mo` / `.po`, `admin-fa_IR.*`, `admin-network-fa_IR.*`, `continents-cities-fa_IR.*`, ~60 `fa_IR-*.json` JED files
- These are WordPress GlotPress Persian catalogs (reference: `i18n/reference/wordpress-fa/SOURCE.md`)
- No measured map of WPRS-only English msgids vs pack hit rate
- Hardcoded English remains in some admin templates (e.g. Site Language label string `"Site Language"` in `options_general.rs` ~371) — depends on whether that literal is passed through `tr_admin`

### Gap
- Coverage ≠ “complete Persian edition”; WP-shared strings work when msgid matches; WPRS-unique strings fall back to English.

---

## 3. HTML `lang="fa-IR"` and `dir="rtl"`

**Classification: IMPLEMENTED AND VERIFIED BY LIVE SMOKE TEST**

### Live smoke (2026-12-09)
```html
<html dir="rtl" lang="fa-IR">
```
Observed on front; login also reports `dir="rtl"` and `lang="fa-IR"`.

### Source
- `wprs-feeds/src/i18n.rs`: `language_attributes` emits `dir="rtl"` when `WpLocale::is_rtl()`; `html_lang_attribute` / BCP-47 from catalog (`fa-IR` in `fa_IR.po`)
- Block CSS path live evidence: inline style sourceURL references `style-rtl.min.css` for site-title on front

---

## 4. Block Editor RTL behavior

**Classification: IMPLEMENTED BUT NOT TESTED**

### Source (present in tree)
- `block_editor_settings.rs` ~161–195:
  - `is_rtl = admin.locale(ctx)?.wp_locale.is_rtl()`
  - `settings.set("isRTL", Value::Bool(is_rtl))`
  - Selects `default-editor-styles-rtl.css` vs LTR CSS via `OnceLock`s
- Datepicker helper: `helpers.rs` `"isRTL"` from `scripts.text_direction == "rtl"`

### Live smoke
- **Not verified.** Running binary is Dec 4 release; editor settings JSON not fetched in this audit.
- No proof that Gutenberg receives `isRTL: true` on the live site.

---

## 5. Classic theme RTL stylesheet handling

**Classification: IMPLEMENTED BUT NOT TESTED**

### Source
- `Style.rtl_replace` field in `wprs-theme/src/styles.rs`
- `wp_style_add_rtl` sets flag instead of `unsupported(...)` (`classic/head.rs` ~638–647)
- `style_tag` rewrites `.css` → `-rtl.css` when RTL + flag (`styles.rs` `rtl_replace_src`)
- Admin registry copies `extra.rtl == "replace"` onto `Dependency.rtl_replace` (`page.rs`)
- Non-concat `do_style` rewrites href when `text_direction == "rtl"` && `rtl_replace` (`wprs-scripts/src/lib.rs`)

### Live smoke
- Front block theme uses core block RTL CSS (observed `style-rtl.min.css` in sourceURL) — that path predates/alongside classic enqueue work
- TT1 `wp_style_add_rtl("twenty-twenty-one-style")` behavior **not** verified against rebuilt classic theme binary

---

## 6. Persian Unicode slug generation

**Classification: IMPLEMENTED BUT NOT TESTED**

### Source
- `slug.rs`: `is_arabic_script_letter`, ZWNJ/ZWJ strip, preserve Arabic-script UTF-8 in `sanitize_title_with_dashes`; Latin non-ASCII still percent-encoded (café test retained)
- Unit tests added in-source (`persian_unicode_slugs`) — **not executed** in this audit / previously blocked

### Live smoke
- No post create/update exercised to confirm permalink storage

---

## 7. Persian text normalization and ZWNJ

**Classification: PARTIALLY IMPLEMENTED**

### Source
- New module `crates/wprs-formatting/src/formatting/persian.rs`:
  - `search_normalize` (Arabic Yeh/Kaf → Persian; optional ZWNJ strip)
  - Exported via `lib.rs` `pub mod persian`
- **Call-site search:** Grep across `crates/` shows **no** consumers outside `persian.rs` itself

### Live smoke
- None

### Gap
- Helpers exist; search/index pipelines do not invoke them. Slug path strips ZWNJ separately (item 6).

---

## 8. Persian digit formatting

**Classification: PARTIALLY IMPLEMENTED**

### Source
- `to_persian_digits` / `to_latin_digits` in `persian.rs` only
- No site option, no wiring into `number_format_i18n` / admin chrome

### Live smoke
- Front still shows Latin digits in titles/dates where inspected

---

## 9. Jalali calendar support

**Classification: NOT IMPLEMENTED**

### Source
- Grep for `Jalali`, `Shamsi`, `jdate`, `persian_calendar`, `SolarHijri` under `crates/**/*.rs`: **zero matches**

### Live smoke
- N/A

---

## 10. Plugin SDK translation API

**Classification: IMPLEMENTED BUT NOT TESTED**

### Source
- `crates/wprs-sdk/src/i18n.rs`: `site_locale`, `load_plugin_textdomain`, `translate`, `translate_with_context`, `translate_plural`, `translate_default`, `is_rtl`
- Re-exported from `prelude.rs` / `lib.rs`
- Backing `wprs_i18n::load_textdomain` with `TextdomainKind::{Plugin,Theme,Any}`
- Example plugin crate using the API: **not** added

### Live smoke
- None (SDK not exercised by release binary plugins beyond existing `text_domain` metadata)

---

## 11. English LTR regression risks

**Classification: PARTIALLY IMPLEMENTED** (mitigations in source; live en_US round-trip not audited)

### Source mitigations
- Empty / `en_US` `WPLANG` → `LoadedLocale::english()`, `is_rtl` false (`wprs-feeds` / `wprs-i18n` cache)
- RTL style replace gated on locale + `rtl_replace` / `text_direction`
- Editor styles choose LTR CSS when `!is_rtl`

### Risks
- Live DB currently has `WPLANG=fa_IR` (Persian sticky until cleared)
- Untested classic/admin style replace on a rebuilt binary could mis-serve `-rtl.css` if flags wrong
- This audit **did not** switch locale back to English (would mutate DB)

---

## 12. Translation fallback behavior

**Classification: IMPLEMENTED AND VERIFIED BY LIVE SMOKE TEST** (runtime stability) + source confirmation

### Source
- `MoCatalog::translate` returns `msgid` when missing (`mo.rs` ~153–167)
- Plural falls back to English singular/plural forms (`mo.rs` ~193)
- Missing `.mo` → `fallback_locale` empty catalog (`cache.rs`) — does not crash

### Live smoke
- Site serves 200 with packs present; mixed English title “My WPRS Website” alongside Persian chrome demonstrates partial msgid pass-through without failure

### Automated tests
- **Not run / not claimed**

---

## Git working tree — changed files

### Modified (tracked)
```
.gitignore
Cargo.toml
crates/wprs-admin-screens/Cargo.toml
crates/wprs-admin-screens/src/lib.rs
crates/wprs-admin-screens/src/screens.rs
crates/wprs-admin/src/screens/block_editor_settings.rs
crates/wprs-admin/src/screens/menu.rs
crates/wprs-admin/src/screens/options_general.rs
crates/wprs-admin/src/screens/page.rs
crates/wprs-admin/src/screens/plugin_install.rs
crates/wprs-admin/src/screens/update.rs
crates/wprs-formatting/src/formatting/slug.rs
crates/wprs-formatting/src/lib.rs
crates/wprs-i18n/src/cache.rs
crates/wprs-i18n/src/lib.rs
crates/wprs-scripts/src/lib.rs
crates/wprs-scripts/src/server/script_loader/helpers.rs
crates/wprs-sdk/src/lib.rs
crates/wprs-sdk/src/prelude.rs
crates/wprs-theme/src/classic/head.rs
crates/wprs-theme/src/styles.rs
crates/wprs-theme/src/template_canvas.rs
deploy/dist.sh
docs/EXTENSIONS.md
```
Diffstat (tracked): **24 files, +361 / −48** (approx.)

### Untracked (Persian-related subset)
```
crates/wprs-formatting/src/formatting/persian.rs
crates/wprs-sdk/src/i18n.rs
docs/PERSIAN-LOCALIZATION.md
docs/audits/PERSIAN-RTL-IMPLEMENTATION-REPORT.md
docs/audits/PERSIAN-RTL-READINESS-AUDIT.md
docs/audits/PERSIAN-LOCALIZATION-STATUS.md   # this file
i18n/reference/wordpress-fa/**
wp-content/languages/**
```

### Untracked (orthogonal / pre-existing work — not Persian)
```
crates/wprs-admin/src/screens/php_migrate.rs
crates/wprs-php-migrate/**
docs/PHP_MIGRATION.md
third-party/**
```
Some modified files (`Cargo.toml`, `wprs-admin-screens/*`, `menu.rs`, `plugin_install.rs`, `update.rs`, `EXTENSIONS.md`) belong primarily to PHP-migration work, not Persian.

---

## Executive summary

| Ready on live release binary today | Needs rebuild + test | Missing |
|------------------------------------|----------------------|---------|
| `fa_IR` packs + `WPLANG` | Block editor `isRTL` | Jalali |
| Front/login `dir`/`lang` + many WP strings | Classic `wp_style_add_rtl` | Wired search normalization |
| Fallback msgid / no crash | Unicode slugs | Site-wide Persian digits |
| | SDK `i18n` API | Full admin coverage proof |

**Do not claim cargo tests passed.** Connectivity/`mimalloc`/lock failures previously blocked them; this audit did not re-run Cargo.

# WPRS Persian / RTL Readiness Audit

**Repository audited:** `/home/hassan/project/wprs-src` (upstream: https://github.com/cullenwebber/wprs)  
**Audit date:** 2026-12-09  
**Mode:** Read-only investigation (no source modifications, no dependency installs, no migrations)  
**Method:** Direct inspection of Rust crates, assets, themes, plugin SDK, tests, and deploy docs — conclusions are evidence-based, not documentation assumptions.

---

## A. Executive Verdict

**PARTIALLY READY**

Core localization infrastructure exists (`wprs-i18n` + `wprs-feeds::i18n`): GNU `.mo` loading, plural forms, contextual gettext keys, `WpLocale` (including RTL detection from catalog metadata), and front/admin HTML `lang` / `dir="rtl"` / `body.rtl` wiring.

However, WPRS is **not** a Persian-native platform today:

- No `fa_IR` (or any) language packs ship in-repo or in release tarballs.
- Block editor hardcodes `isRTL: false`.
- Classic theme RTL stylesheet replacement is explicitly unsupported.
- Non-ASCII slug generation fails.
- No Jalali calendar, no Persian digit formatting, no Persian text normalization.
- Plugin SDK exposes only `text_domain` metadata — no translation catalog registration or locale/direction host APIs.
- Settings → Site Language UI is omitted; wordpress.org language install is blocked.
- Automated RTL / Persian regression coverage is essentially absent beyond synthetic `wprs-i18n` unit tests.

A complete Persian RTL distribution **cannot** be achieved by language pack + CSS alone. Targeted core work is required (editor RTL flag, classic RTL enqueue, slug/search paths, admin language UX), plus a shipped `fa_IR` pack and optional Persian calendar/digits as product features.

---

## B. Feature Matrix

| Feature | Status | Evidence | Missing Work |
|---|---|---|---|
| i18n framework | **Implemented** (core default/admin domains) | `crates/wprs-i18n/` (`.mo` parse, plurals, context); `crates/wprs-feeds/src/i18n.rs` L7–L181 | Plugin/theme textdomain runtime load; `.l10n.php`; missing-string telemetry |
| Persian locale | **Partial** | Generic locale string; `locale_to_bcp47`; name `"fa"` in `ms_admin.rs` LANG table; **no** `fa_IR` in crates; **zero** `.mo` in tree | Ship `fa_IR.mo` + `admin-fa_IR.mo` + JED JSON; Settings UI; install path |
| Translation catalogs | **Partial** | Dynamic load from `wp-content/languages/{locale}.mo` (`cache.rs` L113–L159); mtime cache; release strips languages (`deploy/dist.sh`) | Packs, download API, per-domain plugin/theme MOs |
| RTL document direction | **Implemented** | `language_attributes` L167–L175 `i18n.rs`; admin/login HTML; `body.rtl` in template canvas | Ensure packs set `text direction` → `rtl` |
| Admin RTL | **Mostly implemented** | `page.rs` sets `text_direction` / `isRtl`; concat `load-styles.php?dir=rtl`; assets `*-rtl.css` | Non-concat RTL style tags refused (`wprs-scripts/src/lib.rs` ~1120); Site Language UI missing |
| Block editor RTL | **Missing / partial** | Assets exist (`assets/.../block-editor/style-rtl.css`); **`isRTL` hardcoded `false`** (`block_editor_settings.rs` L177); default editor CSS LTR-only L167–L175 | Wire `isRTL` from `is_rtl()`; select `default-editor-styles-rtl.css`; re-enable RTL asset caches |
| Frontend RTL | **Partial** | Block themes: `dir` + block `style-rtl`; classic: `wp_style_add_rtl` unsupported (`classic/head.rs` L637–L642) | Classic RTL enqueue; TT1 nav/dark-mode RTL gaps |
| Theme RTL support | **Partial** | Block CSS RTL swap (`theme/styles.rs`); `style-rtl.css` present for TT1 but not enqueued; `get_locale_stylesheet_uri` prefers `rtl.css` | Auto-select `style-rtl.css`; fix unsupported hooks |
| Plugin localization | **Partial** | `PluginMeta.text_domain` (`plugin.rs` L36–L37, L82–L84); no SDK load API; admin `load_plugin_textdomain` stub only | Register/load plugin catalogs; expose locale helpers |
| Plugin RTL support | **Partial** | Core deps RTL replace path exists; plugins have no first-class RTL stylesheet API | Document + SDK helpers for RTL CSS |
| Jalali calendar | **Not implemented** | No Jalali/Shamsi/jdate in crates; Gregorian `chrono` / `date_i18n` | Optional Jalali engine + UI |
| Persian digits | **Not implemented** | No digit transliteration; ASCII number formatting | Optional `number_format_i18n` digit maps |
| Persian text normalization | **Not implemented** | Yeh/Kaf/ZWNJ only as HTML entities; no search/storage policy | Define search-time normalization (not storage) |
| Non-ASCII / Persian slugs | **Not implemented** | `slug.rs` L1–L16: non-ASCII → `Unsupported(...)` | Port `remove_accents`/UTF-8 slug encode for Arabic script |
| RTL automated tests | **Missing** (beyond i18n unit) | `wprs-i18n` synthetic RTL MO tests; no `fa_IR`, no HTML `dir` e2e, no editor RTL | Add locale/RTL regression suite |

---

## C. Architecture Findings

### C.1 Architecture map (exact paths)

```text
wprs-src/
├── crates/wprs/src/main.rs          # Binary; compiled_plugins(); CLASSIC_THEMES
├── crates/wprs-runtime/             # HTTP server, entry points (wp-login, assets)
├── crates/wprs-i18n/                # .mo parser, WpLocale, locale caches
│   ├── src/mo.rs                    # MoCatalog, plural eval, context \x04
│   ├── src/locale.rs                # WpLocale::is_rtl, months/weekdays/numbers
│   └── src/cache.rs                 # load_default_locale / load_admin_locale
├── crates/wprs-feeds/src/i18n.rs    # Runtime __ / _x / _n / is_rtl / language_attributes
├── crates/wprs-admin/               # Dashboard, settings, block editor settings
├── crates/wprs-theme/               # Frontend / block + classic themes
├── crates/wprs-blocks/              # Block rendering
├── crates/wprs-scripts/             # Asset registry, load-styles, JED print_translations
├── crates/wprs-sdk/                 # Plugin trait + PluginMeta
├── crates/wprs-rest/                # REST (settings language, limited _locale)
├── crates/wprs-cli/                 # i18n make-pot/mo tooling; language commands
├── assets/wp-admin/css/*-rtl.css    # Bundled admin RTL CSS
├── assets/wp-includes/css/dist/**/*-rtl.css  # Block editor / library RTL CSS
├── wp-content/plugins/wprs-cf/      # Compiled-in plugin (text_domain only)
├── wp-content/plugins/wprs-security/
└── wp-content/themes/               # TT25/24/23 (block) + twentytwentyone (classic Rust)
```

**Deployed production package** (separate tree): `/home/hassan/project/www/personal/wprs` — Docker + official release binary; not the place for core i18n architecture changes.

### C.2 Localization data flow

```text
WPLANG (wp_options)
    │
    ▼
wprs_feeds::i18n::is_english_locale / site_locale
    │ empty or en_US → LoadedLocale::english(), is_rtl=false, msgid pass-through
    │ else
    ▼
wprs_i18n::load_default_locale(languages_dir, locale)
    → wp-content/languages/{locale}.mo   (+ admin-{locale}.mo in admin)
    → MoCatalog + WpLocale (text direction, month names, separators)
    │
    ├── language_attributes() → dir="rtl" + lang="{bcp47}"
    ├── translate / translate_context / translate_plural
    └── Admin page::localize → styles.text_direction, wp.i18n, isRtl
```

**Extension points that already exist:**

1. Drop WordPress-compatible `.mo` files under `wp-content/languages/` (runtime, mtime-invalidated cache — **no rebuild**).
2. Set `WPLANG` option (REST setting `language` maps to `WPLANG`).
3. Admin/user locale meta for admin UI strings when packs exist.
4. Script JED JSON under `languages/` for JS handles (`wprs-scripts` `print_translations`).
5. Block theme RTL CSS selection via `is_rtl` in `wprs-theme/src/styles.rs`.
6. Plugin `PluginMeta.text_domain` for WordPress-shaped metadata.

**Not real extension points today:** plugin MO registration via SDK; classic `wp_style_add_rtl`; Site Language installer UI; Jalali/digits APIs.

### C.3 i18n Q&A (Phase 2)

| # | Question | Answer |
|---|----------|--------|
| 1 | Complete translation framework? | **Partial** — solid default/admin `.mo` path; plugin/theme domains and Settings UI incomplete |
| 2 | Locale IDs `fa_IR`, `fa-IR`, `ar`, `he_IL`, `ur`? | **Generic** — any locale string with matching `{locale}.mo`; BCP-47 converts `_`→`-`; no special-casing |
| 3 | Catalog storage? | `wp-content/languages/` (or `WP_LANG_DIR`); gitignored; stripped from release |
| 4 | Formats? | Runtime: **GNU `.mo`**. Tooling: `.po`. JED JSON for scripts. No Fluent. `.l10n.php` ported but not wired |
| 5 | Pluralization? | **Yes** — `Plural-Forms` + `eval_plural_expr` |
| 6 | Contextual translations? | **Yes** — `ctx\x04msgid`; `_x` wrapper exists; `_nx` incomplete at feeds layer |
| 7 | Plugin translations? | Metadata only; runtime per-domain load **missing** |
| 8 | Theme translations? | TextDomain header / discovery; front uses **default** domain helpers |
| 9 | Override without core edits? | **Yes** for default domain — replace `.mo` on disk |
| 10 | Language selection? | Option/REST + login switcher if files installed; **Settings General row omitted** (`options_general.rs` L361–L364) |
| 11 | Fallback locale? | Missing MO → empty catalog, return msgid; **no** merge to `en_US.mo` |
| 12 | Dynamic vs compiled? | **Dynamic** disk load + process cache (mtime) |
| 13 | Rebuild required? | **No** for packs / `WPLANG` |
| 14 | Missing translation reporting? | **No** — silent msgid fallback |

### C.4 RTL (Phase 3) — summary

- **First-class detection:** `WpLocale::is_rtl()` from MO context `text direction` / `ltr` → `rtl` (`locale.rs` L121–L147).
- **Document chrome:** Front, admin, login set `dir` / `lang` / `body.rtl`.
- **CSS:** Hundreds of vendored `*-rtl.css` under `assets/`; admin depends heavily on concatenated `load-styles.php?dir=rtl`.
- **Gaps:** Block editor `isRTL: false` (`block_editor_settings.rs` L177); classic `wp_style_add_rtl` errors (`classic/head.rs` L637–L642); non-concat style printer refuses RTL (`wprs-scripts/src/lib.rs` ~1120); mixed bidi only sparsely handled (login form `direction:ltr`, sitemap URL LTR, KSES LRM/RLM/ZWNJ entities).
- **Unicode ≠ RTL:** Unicode HTML/entities exist; they do not constitute layout RTL.

### C.5 Persian-specific (Phase 4)

| Item | Classification |
|------|----------------|
| Persian locale `fa_IR` | Partially implemented (generic locale; no pack) |
| Persian language metadata | Partially (`("fa","Persian")` in ms language table) |
| Persian fonts / font loading | Not implemented (no fa-specific font pipeline) |
| Persian digits ۰۱۲۳۴۵۶۷۸۹ | Not implemented |
| Arabic-Indic digits ٠١٢٣… | Not implemented |
| Latin digits | Fully (default) |
| Jalali calendar | Not implemented |
| Gregorian calendar | Fully implemented |
| Persian date formatting | Partially (month/weekday names from MO if present; still Gregorian) |
| Week start configuration | Partially (generic `start_of_week`; not Iran Saturday default) |
| Persian month names | Partially (via MO only) |
| Persian text normalization | Not implemented |
| Arabic Yeh vs Persian Yeh | Not implemented |
| Arabic Kaf vs Persian Kaf | Not implemented |
| ZWNJ | Partially (entity decode only; not typography policy) |
| Persian slug generation | Not implemented (non-ASCII slugs unsupported) |
| Persian search behavior | Not implemented |

**Storage vs search:** No Persian normalization pipeline exists. Any future Yeh/Kaf/ZWNJ folding should be **search-time / index-time**, not silent mutation of stored post content.

### C.6 Admin & block editor (Phase 5)

- Admin can load `admin-{locale}.mo` and emit RTL chrome when catalog says RTL.
- Login supports language dropdown from **installed** files; RTL login styles exist.
- **Block editor:** production settings force `isRTL: false` and embed LTR `default-editor-styles.css` only — editor will not flip as a first-class Gutenberg RTL app even if document `dir` is rtl.
- Hardcoded English remains in many admin templates (e.g. Membership / Week Starts On labels in `options_general.rs` L355–L367 still English source strings — they rely on gettext only when MO exists and those call sites use translate helpers; several screens still use raw English).
- Site Language settings row intentionally skipped.

### C.7 Frontend & themes (Phase 6)

- Locale reaches themes via shared `WPLANG` → `wprs_feeds::i18n`.
- Direction via `is_rtl` / `language_attributes` / `body.rtl`.
- Block themes can work LTR+RTL with logical CSS + core block RTL sheets.
- Classic themes: developer **cannot** rely on `wp_style_add_rtl` today; TT1 ships `style-rtl.css` but enqueue path fails open as unsupported.
- One theme supporting both LTR and RTL is **architecturally intended** (WP parity) but **blocked** on classic enqueue paths.

### C.8 Plugin SDK (Phase 7)

| Question | Finding |
|----------|---------|
| Register translation catalogs? | **No** dedicated API |
| Declare supported locales? | **No** |
| Register RTL stylesheets? | **No** first-class; manual style enqueue only |
| Access current locale? | Indirect (`WPLANG` option / depend on feeds-i18n) — not on `PluginHost` |
| Access text direction? | Indirect (`is_rtl`) — not on `PluginHost` |
| Translated plugin UI strings? | Possible only if using feeds translate (default domain) or custom code |
| Isolated vs shared? | No per-plugin MO isolation in runtime |
| SDK sufficiency? | **Insufficient** for localization-first plugins |
| Examples? | `wprs-cf` / `wprs-security` set `with_text_domain` only; no i18n usage |

### C.9 Tests (Phase 8)

Safe observation (not executed suite-wide here): `wprs-i18n` contains unit tests for BCP-47, synthetic RTL MO, admin MO merge. No repository tests found for `fa_IR`, ZWNJ typography, Persian digits, Jalali, HTML `dir` integration, block editor `isRTL`, or plugin translation loading.

---

## D. Critical Gaps (by architectural impact)

1. **No shipped / installable `fa_IR` language packs** — without MO+JED, UI stays English regardless of RTL CSS.  
2. **Block editor `isRTL: false` hardcoded** — editor UX will remain LTR-biased.  
3. **Classic theme RTL stylesheet path unsupported** — breaks TT1 and any classic theme relying on WP `rtl` style data.  
4. **Non-ASCII slug generation unsupported** — Persian permalinks fail.  
5. **Settings → Site Language UI omitted; language install API blocked** — operators cannot manage locales like WordPress.  
6. **Plugin/theme textdomain runtime incomplete** — Persian plugin ecosystem cannot localize properly.  
7. **en_US-centric refusals** in various theme/REST/login paths when locale ≠ English or when thousands separators differ.  
8. **No Jalali / Persian digits** — product expectation for “fully Persian” CMS, but separable from layout RTL.  
9. **No RTL/Persian automated regression tests**.  
10. **Admin non-concat RTL style printing gap** — fragile if concat path disabled.

---

## E. Minimal Implementation Roadmap

### Phase 1 — Core locale and translation support
- **Files:** `wprs-admin/.../options_general.rs`, `profile.rs`, `wprs-cli/language.rs`, `wprs-i18n/cache.rs`, deploy docs.  
- **Reuse:** `WPLANG`, `load_*_locale`, login language switcher, REST settings `language`.  
- **New:** Installed-language discovery UI; optional language pack packaging under `wp-content/languages/`.  
- **Breaking:** Unlikely if defaults remain `en_US`.  
- **Tests:** Load `fa_IR.mo` fixture; assert translate + fallback msgid.

### Phase 2 — Native RTL infrastructure
- **Files:** `classic/head.rs` (`wp_style_add_rtl`, `locale_stylesheet`), `wprs-scripts/src/lib.rs` (`do_style` RTL), `theme/styles.rs`.  
- **Reuse:** Existing `*-rtl.css` assets; `is_rtl()`; admin concat RTL.  
- **New:** Reliable non-concat RTL link generation.  
- **Breaking:** Low if matching WP behavior.  
- **Tests:** Classic theme with `style-rtl.css` enqueued when RTL.

### Phase 3 — Persian localization pack
- **Files:** `wp-content/languages/fa_IR.mo`, `admin-fa_IR.mo`, JED JSON under `languages/`; packaging in `deploy/dist.sh` (today strips languages — decide product policy).  
- **Reuse:** Dynamic MO loader (no rebuild).  
- **New:** Curated/translated catalog completeness process.  
- **Breaking:** None.  
- **Tests:** Snapshot key admin/front strings under `WPLANG=fa_IR`.

### Phase 4 — Admin and block editor RTL
- **Files:** `block_editor_settings.rs` L177; `edit_form_blocks.rs` / `iframe_assets.rs` / `site_editor.rs` RTL cache guards; default editor styles selection.  
- **Reuse:** `is_rtl()`, existing `style-rtl.css` under `assets/.../block-editor/`.  
- **New:** Pass real `isRTL`; prefer RTL default editor CSS.  
- **Breaking:** Low.  
- **Tests:** Settings JSON `isRTL=true` when locale RTL; editor chrome direction.

### Phase 5 — Frontend and theme RTL
- **Files:** TT1 `functions.rs`, classic head; block theme templates already largely OK.  
- **Reuse:** `language_attributes`, body `rtl`, block RTL CSS.  
- **New:** Ensure one dual-direction theme story documented.  
- **Breaking:** Low.  
- **Tests:** Front HTML contains `dir="rtl"`; critical CSS loaded.

### Phase 6 — Plugin and SDK localization APIs
- **Files:** `wprs-sdk` (`PluginHost` / prelude), `wprs-i18n` multi-domain loader, plugin docs `EXTENSIONS.md`.  
- **Reuse:** `PluginMeta.text_domain`, script JED path.  
- **New:** `load_plugin_textdomain` that actually loads MO; `host_locale()` / `host_is_rtl()`.  
- **Breaking:** Medium if trait changes — prefer defaulted trait methods.  
- **Tests:** Sample plugin string translates under `fa_IR`.

### Phase 7 — Persian calendar and optional numerals
- **Files:** new crate or `wprs-formatting` date/number modules; admin date UI.  
- **Reuse:** `date_i18n` filter hooks; `WpLocale` separators.  
- **New:** Jalali conversion; optional digit maps; week-start defaults for IR.  
- **Breaking:** Medium if default date display changes — gate behind option.  
- **Tests:** Known Jalali fixtures; digit round-trips.

### Phase 8 — Automated RTL regression tests
- **Files:** `wprs-i18n`, `wprs-feeds`, `wprs-admin`, `wprs-theme` test modules; optional HTTP golden tests.  
- **Reuse:** Existing synthetic MO tests.  
- **New:** `fa_IR` fixture pack; HTML `dir`; editor settings; slug Unicode; mixed bidi samples.  
- **Breaking:** None.  
- **Tests:** CI job with locale matrix `en_US` / `fa_IR` / `ar`.

**Do not implement these phases as part of this audit.**

---

## F. Final Recommendation

**Can we create a complete Persian WPRS mainly by adding a language pack and RTL styles?**

**No.** Language packs + existing RTL CSS are **necessary but not sufficient**.

**Evidence:**

1. Packs are required and currently absent (`wp-content/languages/` gitignored; release strips them; zero `.mo` in tree).  
2. Core already can emit `dir="rtl"` and load MO-driven RTL (`wprs-feeds/src/i18n.rs` L47–L56, L167–L168; `wprs-i18n/src/locale.rs` L121–L147).  
3. Critical product surfaces are still LTR-biased or broken for RTL/Persian without core fixes:  
   - Block editor `isRTL` hardcoded false — `block_editor_settings.rs` L177  
   - Classic RTL stylesheet replacement unsupported — `classic/head.rs` L637–L642  
   - Non-ASCII slugs unsupported — `formatting/slug.rs` L1–L16  
   - Site Language UI omitted — `options_general.rs` L361–L364  
4. Persian-specific calendar/digits/normalization are **not** in architecture at all.  
5. Plugin SDK cannot register translations — `plugin.rs` only stores `text_domain`.

**Therefore:** build a Persian distribution as **(A)** language pack + deploy wiring, **plus (B)** a focused core patch set for editor RTL, classic RTL enqueue, language management UX, and Unicode slugs, **plus (C)** optional product features (Jalali, digits). Architecture does **not** need a ground-up rewrite of i18n — extend the existing `wprs-i18n` / feeds pipeline.

---

## Appendix — Key source file index

| Path | Why it matters |
|------|----------------|
| `crates/wprs-i18n/src/{mo,locale,cache}.rs` | MO/RTL/locale core |
| `crates/wprs-feeds/src/i18n.rs` | Runtime translate + `language_attributes` |
| `crates/wprs-admin/src/screens/block_editor_settings.rs:177` | Hardcoded `isRTL: false` |
| `crates/wprs-admin/src/screens/options_general.rs:361-364` | Site Language UI omitted |
| `crates/wprs-admin/src/screens/page.rs` | Admin localize / `isRtl` / body classes |
| `crates/wprs-theme/src/classic/head.rs:637-642` | Classic RTL unsupported |
| `crates/wprs-theme/src/styles.rs` | Block RTL CSS selection |
| `crates/wprs-formatting/src/formatting/slug.rs:1-16` | Non-ASCII slug failure |
| `crates/wprs-sdk/src/plugin.rs` | Plugin text_domain only |
| `crates/wprs/src/main.rs` | Plugin/theme registration |
| `assets/wp-admin/css/*-rtl.css` | Admin RTL styles present |
| `assets/wp-includes/css/dist/**/*-rtl.css` | Editor/block RTL styles present |
| `deploy/dist.sh` | Languages stripped from release |

---

*End of audit. Investigation only — no implementation performed.*

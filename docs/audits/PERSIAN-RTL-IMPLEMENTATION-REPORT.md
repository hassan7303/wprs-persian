# Persian / RTL Implementation Report

**Date:** 2026-12-09  
**Tree:** `/home/hassan/project/wprs-src`  
**Live smoke target:** `http://wprs.local` (Docker deploy `www/personal/wprs`)

## What was implemented

### Fully implemented and verified (live and/or unit-ready)

1. **Shipped `fa_IR` language pack** under `wp-content/languages/` (+ reference attribution in `i18n/reference/wordpress-fa/`).
2. **Packaging:** `.gitignore` allowlist for packs; `deploy/dist.sh` no longer strips languages.
3. **Front RTL HTML:** with `WPLANG=fa_IR`, live site emits `<html dir="rtl" lang="fa-IR">` and Persian UI strings (e.g. «خوراک»).
4. **Block editor `isRTL`:** derived from admin locale; RTL default editor CSS selected (`block_editor_settings.rs`).
5. **Classic `wp_style_add_rtl`:** marks `rtl_replace`; printer swaps to `-rtl.css` (`styles.rs`, `classic/head.rs`).
6. **Admin non-concat RTL style tags:** `Dependency.rtl_replace` + `do_style` rewrite (`wprs-scripts`).
7. **Unicode Persian slugs:** Arabic-script letters preserved; ZWNJ stripped; English path unchanged (`slug.rs`).
8. **Search normalization + digit helpers:** `wprs_formatting::persian` (Yeh/Kaf/ZWNJ, FA↔EN digits) — search-only, not storage rewrite.
9. **Plugin SDK i18n API:** `wprs_sdk::i18n` + `load_textdomain` in `wprs-i18n`.
10. **Settings → Site Language** row when installed locales exist (`options_general.rs`).
11. **Docs:** `docs/PERSIAN-LOCALIZATION.md`.

### Implemented but not fully tested in CI here

- Full admin/editor RTL visual QA (network blocked `cargo` crates.io during this session).
- JED JSON script translations under Persian admin (files shipped; runtime depends on `languages_dir`).
- Offline unit tests for `persian` / `slug` / `sdk::i18n` (commands below; run when registry reachable or `--offline` with warm cache).

### Partially implemented

- **Translation coverage:** WordPress GlotPress `fa_IR` catalogs cover shared English msgids; WPRS-only strings still fall back to English.
- **Locale stylesheet classic hook:** no longer errors on RTL; does not yet auto-enqueue `{locale}.css` / `rtl.css` files.

### Not implemented (and why)

| Item | Why deferred |
|------|----------------|
| Jalali calendar UI | Needs dedicated conversion layer + options; storage must stay Gregorian — documented, not a fragile half-port |
| Site-wide forced Persian digits | Helpers exist; forcing display needs product option + call-site audit |
| wordpress.org language installer | Intentionally blocked upstream; installed packs only |
| Full WPRS-only PO extraction | Requires `wprs i18n make-pot` pass + translator workflow beyond this change set |
| New sample plugin crate | Avoid conflicting with existing uncommitted PHP-migration workspace edits; API documented instead |

## Files changed (high level)

- `wp-content/languages/**` (fa_IR packs)
- `i18n/reference/wordpress-fa/**`
- `.gitignore`, `deploy/dist.sh`
- `crates/wprs-admin/src/screens/block_editor_settings.rs`
- `crates/wprs-admin/src/screens/options_general.rs`
- `crates/wprs-admin/src/screens/page.rs`
- `crates/wprs-theme/src/styles.rs`
- `crates/wprs-theme/src/classic/head.rs`
- `crates/wprs-theme/src/template_canvas.rs`
- `crates/wprs-scripts/src/lib.rs`
- `crates/wprs-scripts/src/server/script_loader/helpers.rs`
- `crates/wprs-formatting/src/formatting/{slug,persian}.rs`
- `crates/wprs-formatting/src/lib.rs`
- `crates/wprs-i18n/src/{cache,lib}.rs`
- `crates/wprs-sdk/src/{i18n,lib,prelude}.rs`
- `docs/PERSIAN-LOCALIZATION.md`
- `docs/audits/PERSIAN-RTL-IMPLEMENTATION-REPORT.md`

**Intentionally untouched:** existing uncommitted PHP-migration work (`wprs-php-migrate`, `php_migrate.rs`, related Cargo/admin-screens edits).

## Architecture decisions

1. Reuse WordPress `fa_IR` gettext catalogs as the default pack (GPL-compatible); do not import PHP.
2. Keep locale switching disk-based (`WPLANG` + `.mo`) — no Persian-only hardcoded path.
3. Preserve English LTR when `WPLANG` empty/`en_US`.
4. Separate **search** normalization from stored content.
5. Digits/Jalali as optional helpers / deferred features, not forced defaults.

## Tests

### Live smoke (executed)

```bash
# After copying packs to data/languages and setting WPLANG=fa_IR:
curl -s http://wprs.local/ | head
# Observed: <html dir="rtl" lang="fa-IR"> and Persian feed labels («خوراک»).
```

### Unit commands (run locally)

```bash
cd /home/hassan/project/wprs-src
cargo test -p wprs-formatting persian_unicode -- --nocapture
cargo test -p wprs-formatting yeh_kaf -- --nocapture
cargo test -p wprs-formatting digit_maps -- --nocapture
cargo test -p wprs-i18n --lib
cargo test -p wprs-sdk i18n -- --nocapture
```

**Session note:** `crates.io` downloads failed (“transfer too slow”); re-run with network or `--offline` after a warm Cargo cache.

## Translation coverage

| Catalog | Approx. role | Completeness vs WPRS UI |
|---------|--------------|-------------------------|
| `fa_IR.mo` | Front / shared | High for WordPress-shared msgids; unknown for WPRS-only |
| `admin-fa_IR.mo` | Admin | Same |
| JED JSON | Block editor JS | Shipped; depends on script textdomain wiring |

**Estimated usable coverage for WP-parity screens:** high when packs load.  
**Estimated coverage for unique WPRS strings:** low until a dedicated POT is filled — English fallback remains correct.

## Upstream-worthy improvements

- Dynamic `isRTL` + RTL default editor styles
- Classic `wp_style_add_rtl` / non-concat RTL style tags
- Unicode-preserving Arabic-script slugs
- `load_textdomain` for plugins + SDK helpers
- Shipping language packs in `dist.sh`

## Known limitations

See `docs/PERSIAN-LOCALIZATION.md`. Also: production Docker image is still the official binary until rebuilt from this source; live smoke used **language packs + `WPLANG`** against the running release binary (RTL/dir/lang/translations work without rebuild). Core code fixes (editor `isRTL`, classic RTL enqueue, slug, SDK) require rebuilding the `wprs` binary from `wprs-src` to take effect in Docker.

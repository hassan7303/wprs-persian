# PHP Plugin Migration (offline)

WPRS does **not** execute WordPress PHP plugins. This feature analyzes uploaded
PHP plugin ZIP packages and helps migrate a supported subset into native Rust
plugins that use `wprs-sdk`.

## User flow

1. Open **Plugins → PHP Migration** (`/wp-admin/php-migrate.php`).
2. Upload an ordinary WordPress plugin `.zip`.
3. WPRS extracts the archive into `wp-content/cache/php-migrations/<job-id>/`
   (not under `plugins/` or public `uploads/`).
4. WPRS detects the plugin header, parses PHP with a tokenizer/AST (not regex
   as the primary parser), and classifies WordPress API usage against the real
   `wprs-sdk` surface.
5. A JSON + Markdown report is written; a Rust crate and `integration.patch`
   are generated only when v1-safe constructs exist.
6. Review the report and patch. Apply and rebuild **only after explicit approval**.

Uploaded PHP is never executed. Composer is never run on the upload. Cargo
dependencies from the PHP source are never installed.

## Capability

The screen requires `activate_plugins` (not `upload_plugins`) so sites with
`DISALLOW_FILE_MODS=true` can still analyze plugins without changing deploy
config.

## Security limits (defaults)

| Limit | Value |
| --- | ---: |
| Compressed ZIP | 10 MiB |
| Uncompressed total | 50 MiB |
| File count | 500 |
| Single file | 2 MiB |

Rejected: path traversal (`..`), absolute paths, symlinks, non store/deflate
methods. Extracted sources are not publicly served.

## Compatibility scoring

Among findings classified as `SUPPORTED`, `PARTIAL`, `MISSING`, or
`UNSUPPORTED` (`UNKNOWN` excluded):

```text
score = 100 * (supported + 0.5 * partial) / total
```

Rounded to one decimal place. No other heuristics are applied. A percentage is
omitted when the denominator is zero.

## v1 SDK catalog (verified)

| PHP API | Class | WPRS equivalent |
| --- | --- | --- |
| `add_filter` / `add_action` | SUPPORTED | `hooks::add_filter` / `add_action` (+ dynamic variants) |
| `the_content` filter hook | SUPPORTED | `hooks::THE_CONTENT` |
| `get_option` / `update_option` / `add_option` / `delete_option` | SUPPORTED | `options::*` |
| `add_shortcode` | SUPPORTED | `register_shortcode` |
| `esc_*` / `sanitize_*` / `wp_strip_all_tags` | SUPPORTED | formatting helpers |
| `remove_filter` / `remove_action` | PARTIAL | handle-based `remove_hook` |
| `register_rest_route`, CPT, cron, AJAX | MISSING | manual |
| `$wpdb`, `eval`, variable-callables | UNSUPPORTED | rewrite manually |

## Code generation (v1)

Generates a crate modeled on the ReadingTime SDK sample / `wprs new plugin`
scaffold. Currently auto-emits only simple `the_content` filters that append a
static string. Every generated callback includes `// from: path:line`.

Unsupported constructs are listed in the report and **omitted** — never replaced
with empty stubs.

## Applying the integration patch

1. Copy `generated/<slug>/` to `wp-content/plugins/<slug>/` in the source tree.
2. Review `integration.patch` (workspace member, `crates/wprs` dep, `main.rs` register).
3. Apply manually, then `cargo check -p wprs-plugin-<slug>` and rebuild `wprs`
   only after you approve.
4. Activate from **Plugins → Installed Plugins**.

Do not change Docker services or restart containers unless you intend to deploy
a newly built binary.

## Deploy note

The Docker package at `www/personal/wprs` ships the official release binary.
The migration UI appears only after you rebuild from
`/home/hassan/project/wprs-src` and replace that binary.

## Tests

```bash
# Offline isolated workspace (does not require full WPRS crates.io graph):
cd crates/wprs-php-migrate/standalone-workspace
cargo test --offline
```

When the full workspace dependencies are available:

```bash
cargo test -p wprs-php-migrate
```

## Crate layout

- `crates/wprs-php-migrate` — archive, AST analyze, compat, report, codegen, patch
- `crates/wprs-admin/src/screens/php_migrate.rs` — admin UI
- `third-party/miniz_oxide`, `third-party/adler2` — path deps for deflate when
  crates.io is unavailable (deflate inflate for ZIP method 8)

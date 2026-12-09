# WoodMart RTL (WPRS classic theme)

Rust classic-theme port of WoodMart (Iran WoodMart) for [WPRS](https://github.com/cullenwebber/wprs), with RTL defaults. See `CONVERSION_STATUS.md` for coverage.

## Install (compiled-in)

1. Workspace already includes `wp-content/themes/woodmart-rtl` and `wp-content/plugins/wprs-woo`.
2. Rebuild:

```bash
cargo build --release -p wprs
```

3. Enable in `wprs.toml`:

```toml
[themes]
installed = ["woodmart-rtl"]
```

4. Activate:

```bash
./target/release/wprs wp --config=wprs.toml theme activate woodmart-rtl
./target/release/wprs wp --config=wprs.toml plugin activate wprs-woo
```

## Features (0.4.0)

- Classic `Theme` trait templates (`header`/`footer`/`index`/`404`/…)
- Color system → CSS variables via option `woodmart_rtl_colors`
- Header Builder elements from `data/default-header.json` + `header-settings.json`
- Shop routes + product hover variants + cart/checkout/account/wishlist/compare (`wprs-woo`)
- Footer / prefooter / sidebar / searchform / sticky toolbar
- WoodMart `style-rtl.min.css` + Shabnam / woodmart-font assets

## Limits

- Not a 1:1 PHP WoodMart port (Elementor / full XTS panel / WHB admin UI omitted)
- Woo layer uses `wprs-woo` storage API (not full Woo template hierarchy)
- Most of PHP `js/` and Elementor modules are intentionally out of scope

# WoodMart → WPRS Rust conversion status

**Source:** `/home/hassan/project/www/wprs/wp-content/themes/woodmart`  
(Iran WoodMart / `ایران وودمارت` **8.5.5.x**, PHP classic + Elementor)  

**Target:** `/home/hassan/project/www/wprs/wp-content/themes/woodmart-rtl`  
(`wprs-theme-woodmart-rtl` **0.5.0**, compiled into Persian `wprs` binary)

---

## Overall estimate

| Layer | PHP surface | Rust status | Approx. coverage |
|-------|-------------|-------------|------------------|
| Classic root templates | 28 PHP | 8 classic handlers + shop path routing + 404/search/maintenance + comments | **~60%** of root template *roles* |
| WooCommerce overrides | 93 PHP | Shop/product/cart/checkout/account/wishlist/compare + hover + shop filters area | **~45%** of WC *page roles* |
| XTS theme options (settings IDs) | ~664 unique IDs | Defaults + meta names + admin UI (74 sections) + OPTIONS.md | **~98%** of option *IDs* + labeled admin |
| Header builder (WHB) | Large PHP module | JSON structure + all element types + admin JSON editor | **~75%** of element types |
| Footer builder | Footer/prefooter/copyrights options | Dedicated footer builder admin + front render | **~70%** classic (no Elementor footer) |
| Admin / XTS dashboard | Large `inc/admin` | woodmart-xts plugin: options / colors / header / footer pages | **~40%** interactive UI |
| Elementor / WPBakery / layouts CPT | ~175+ Elementor PHP | **Blocked** on classic Theme trait | **0%** |
| CSS RTL main sheet | `css/style-rtl*.css` + parts | Copied + enqueued + companion + selected parts | **~85%** of main RTL CSS |
| JS libs / scripts | ~356 JS files | `theme.js` (burger, tabs, close-side, scroll-top) | **~2%** |
| Integrations (SEO, lazy-load, patcher, …) | Many modules | Not ported | **~0%** |

**Weighted overall (honest):** roughly **15–22%** of the full PHP WoodMart product.  
**Of the WPRS-feasible classic slice** (templates + options data + WHB shell + Woo routes + RTL CSS): roughly **75–85%**.

---

## Done in Rust (0.5.0)

- Classic templates: `header`, `footer`, `index`, `single`, `page`, `404`, `search`, `archive`
- Shop routes: `/shop`, `/shop/{slug}`, `/cart`, `/checkout`, `/my-account`, `/wishlist`, `/compare`
- Product hover variants + shop filters area (`filters-area`) when `shop_filters` on
- Header banner (`header_banner` / `wd-hb-wrapp`) after body open
- Promo popup + white-label body class (`white_label_theme_name` / dashboard title)
- Single post comments area (`comments-area`) when `page_comments` on
- 664 option defaults + **PHP `name` labels** in meta JSON + section titles
- Admin: options (74 sections), colors, **header builder JSON**, **footer builder**
- WHB-style header tree + header classes/settings
- Footer / prefooter / copyrights / `wd-close-side` / sticky toolbar / page title
- Sidebar (blog + shop) + search form modules
- Enqueued WoodMart `style-rtl.min.css` + RTL parts + Shabnam/woodmart-font assets
- `wd-page-wrapper` / `wd-page-content` / `main#main-content` markup aligned with PHP

---

## Could not convert (and why)

| Item | Why blocked / deferred |
|------|-------------------------|
| **Elementor widgets & theme locations** | Requires Elementor PHP plugin runtime; WPRS classic themes have no Elementor host |
| **WPBakery / Gutenberg WoodMart blocks** | Same — external builders, not classic `Theme` trait |
| **Layouts / floating blocks CPTs** | Depend on Elementor template library + admin CRUD |
| **Full visual WHB drag-and-drop UI** | PHP SPA; Rust exposes JSON editor instead |
| **Full 93 WooCommerce PHP template overrides** | Need 1:1 Woo template hierarchy; current path uses `wprs-woo` storage API |
| **Emails (21 PHP)** | No Woo email renderer in this classic port |
| **Hundreds of shortcodes / widgets** | No shortcode runtime parity for WoodMart’s full set |
| **Most of `js/` (~6.7 MB)** | Would dominate binary/disk; only essential theme JS shipped |

---

## Next increments (recommended)

1. Wire live WP menus into WHB `main-menu` instead of hardcoded links  
2. Persist wishlist/compare in `wprs-woo` storage  
3. Visual WHB row/column editor beyond raw JSON  
4. Keep Elementor documented as permanently out-of-scope unless WPRS gains a page-builder SDK  

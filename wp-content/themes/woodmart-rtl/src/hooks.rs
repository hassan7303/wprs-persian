//! WoodMart action/filter surface mapped onto WPRS classic `add_action`.

use wprs_theme::classic::add_action;
use wprs_theme::{ThemeContext, ThemeError};

/// PHP hooks that are actively bound from Rust (`setup_theme` / templates).
pub const REGISTERED_HOOKS: &[&str] = &[
    "after_setup_theme",
    "wp_enqueue_scripts",
    "wp_head",
    "wp_body_open",
    "wp_footer",
];

/// Representative PHP WoodMart hooks that remain unported (blocked or deferred).
pub const BACKLOG_HOOKS: &[&str] = &[
    "woodmart_after_body_open",
    "woodmart_before_wp_footer",
    "woodmart_page_top_part",
    "woodmart_page_bottom_part",
    "woodmart_after_header",
    "woodmart_get_header_classes",
    "whb_generate_header",
    "woodmart_before_shop_page",
    "woodmart_after_shop_page",
    "woodmart_before_single_product",
    "woodmart_after_single_product",
    "woodmart_main_loop",
    "woodmart_product_action_buttons",
    "woocommerce_before_main_content",
    "woocommerce_after_main_content",
    "woocommerce_before_shop_loop",
    "woocommerce_after_shop_loop",
    "woocommerce_before_single_product_summary",
    "woocommerce_after_single_product_summary",
    "woocommerce_sidebar",
    "elementor/widgets/register",
    "elementor/theme/register_locations",
];

/// Register classic lifecycle hooks used by this theme.
pub fn register_runtime_hooks<C: ThemeContext + 'static>(
    ctx: &mut C,
    after_setup: fn(&mut C) -> Result<(), ThemeError>,
    enqueue: fn(&mut C) -> Result<(), ThemeError>,
) {
    add_action(ctx, "after_setup_theme", "woodmart_rtl_setup", 10, after_setup);
    add_action(ctx, "wp_enqueue_scripts", "woodmart_rtl_assets", 10, enqueue);
}

pub fn registered_count() -> usize {
    REGISTERED_HOOKS.len()
}

pub fn backlog_count() -> usize {
    BACKLOG_HOOKS.len()
}

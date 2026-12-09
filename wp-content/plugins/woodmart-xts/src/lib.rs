#![forbid(unsafe_code)]
//! Companion plugin that exposes WoodMart RTL XTS options in wp-admin.

use wprs_sdk::{Plugin, PluginHost, PluginMeta};

#[derive(Debug, Default, Clone, Copy)]
pub struct WoodmartXtsPlugin;

impl WoodmartXtsPlugin {
    pub const SLUG: &'static str = "woodmart-xts";
    pub const FILE: &'static str = "woodmart-xts/woodmart-xts.php";
    pub const VERSION: &'static str = "0.5.0";

    pub fn plugin_meta() -> PluginMeta {
        PluginMeta::new(Self::SLUG, "قالب وودمارت (XTS)", Self::VERSION)
            .with_file(Self::FILE)
            .with_description("پنل تنظیمات تم وودمارت RTL برای WPRS.")
            .with_author("WPRS Contributors")
            .with_text_domain(Self::SLUG)
    }
}

impl<C: PluginHost + 'static> Plugin<C> for WoodmartXtsPlugin {
    fn meta(&self) -> PluginMeta {
        Self::plugin_meta()
    }

    fn activate(&self, _cx: &mut C) {}

    fn load(&self, cx: &mut C) {
        wprs_theme_woodmart_rtl::admin_ui::register_pages(cx);
    }
}

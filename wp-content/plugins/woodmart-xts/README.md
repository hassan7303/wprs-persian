# قالب وودمارت (XTS)

افزونهٔ همراه تم `woodmart-rtl` برای نمایش منوی تنظیمات در پیشخوان.

## فعال‌سازی (لازم)

منوی «تنظیمات قالب» (`admin.php?page=xts_theme_settings`) فقط وقتی ظاهر می‌شود که این افزونه در `active_plugins` باشد.

```bash
./target/release/wprs wp --config=wprs.serve.toml plugin activate woodmart-xts
```

پس از فعال‌سازی: پیشخوان → **تنظیمات قالب** — سایدبار سلسله‌مراتبی مثل XTS (عمومی / فروشگاه / محصول تکی / …).
